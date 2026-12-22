// SPDX-License-Identifier: GPL-3.0-or-later
//! PC Notifications → Phone (§3.2 P2): forwards selected PC notifications to
//! connected phones when `forward_pc_notifications_to_phone` is enabled in
//! Settings (default `false`, privacy-first).

#[cfg(any(windows, target_os = "linux"))]
use std::sync::OnceLock;
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use nectarlink_core::{MediaAction, Notification, NotificationAction, NotificationError};

use crate::{core_host, settings};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
#[cfg(any(windows, target_os = "linux"))]
static LISTENER: OnceLock<Option<std::thread::Thread>> = OnceLock::new();
static SENT_TEXTS: OnceLock<Mutex<VecDeque<(String, String)>>> = OnceLock::new();
static SENT_TOAST_URLS: OnceLock<Mutex<VecDeque<(String, String, String)>>> = OnceLock::new();
const MAX_TRACKED_TEXTS: usize = 128;

fn remember_text(key: &str, title: &str, text: &str) {
    let combined = match (title.trim().is_empty(), text.trim().is_empty()) {
        (false, false) => format!("{}\n{}", title.trim(), text.trim()),
        (false, true) => title.trim().to_owned(),
        (true, false) => text.trim().to_owned(),
        (true, true) => return,
    };
    let cache = SENT_TEXTS.get_or_init(|| Mutex::new(VecDeque::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= MAX_TRACKED_TEXTS {
        guard.pop_front();
    }
    guard.push_back((key.to_owned(), combined));
}

fn find_text(key: &str) -> Option<String> {
    let cache = SENT_TEXTS.get()?;
    let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    guard.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn remember_toast_url(key: &str, action_id: &str, url: &str) {
    let cache = SENT_TOAST_URLS.get_or_init(|| Mutex::new(VecDeque::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() >= MAX_TRACKED_TEXTS {
        guard.pop_front();
    }
    guard.push_back((key.to_owned(), action_id.to_owned(), url.to_owned()));
}

fn find_toast_url(key: &str, action_id: &str) -> Option<String> {
    let cache = SENT_TOAST_URLS.get()?;
    let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    guard.iter().rev().find(|(k, a, _)| k == key && a == action_id).map(|(_, _, u)| u.clone())
}

/// Built-in PC actions attached to forwarded desktop notifications so phones
/// can act on laptop alerts directly.
fn default_pc_actions() -> Vec<NotificationAction> {
    vec![
        NotificationAction { id: "pc:copy".into(), title: "Copy".into(), reply: false },
        NotificationAction { id: "pc:mute".into(), title: "Mute PC".into(), reply: false },
        NotificationAction { id: "pc:pause_media".into(), title: "Pause media".into(), reply: false },
    ]
}

/// Builds a sanitized [`Notification`] representing a PC notification.
#[cfg(any(target_os = "linux", test))]
pub fn build_pc_notification(
    key: &str,
    app_name: &str,
    title: &str,
    text: &str,
    when_ms: i64,
) -> Option<Notification> {
    build_pc_notification_with_actions(key, app_name, title, text, when_ms, Vec::new())
}

/// Builds a sanitized [`Notification`] with optional extracted + PC actions.
pub fn build_pc_notification_with_actions(
    key: &str,
    app_name: &str,
    title: &str,
    text: &str,
    when_ms: i64,
    mut actions: Vec<NotificationAction>,
) -> Option<Notification> {
    let clean_app = if app_name.trim().is_empty() { "PC".to_owned() } else { app_name.trim().to_owned() };
    for extra in default_pc_actions() {
        if actions.len() >= 5 {
            break;
        }
        if !actions.iter().any(|a| a.id == extra.id) {
            actions.push(extra);
        }
    }
    Notification {
        key: key.to_owned(),
        app: "pc.windows".to_owned(),
        app_name: clean_app,
        title: (!title.trim().is_empty()).then(|| title.trim().to_owned()),
        text: (!text.trim().is_empty()).then(|| text.trim().to_owned()),
        sub: None,
        when: when_ms,
        actions,
        silent: false,
        ongoing: false,
        sounded: false,
        icon: None,
        image: None,
        live: None,
        conversation: None,
    }
    .sanitized()
}

/// Returns `true` when the notification originated from NectarLink itself or a
/// blocked system self-source so we never create a forwarding loop.
#[cfg(any(windows, target_os = "linux", test))]
pub fn is_blocked_self_source(app_name: &str) -> bool {
    let lower = app_name.trim().to_lowercase();
    lower.is_empty()
        || lower.contains("nectarlink")
        || lower == "notify-send"
        || lower == "org.freedesktop.notifications"
}

/// Forwards a captured PC notification if it is not from a blocked self-source,
/// has non-empty content, and `forward_pc_notifications_to_phone` is enabled.
#[cfg(any(windows, target_os = "linux", test))]
pub fn forward_pc_toast(app_name: &str, title: &str, text: &str) -> bool {
    if is_blocked_self_source(app_name) {
        return false;
    }
    if title.trim().is_empty() && text.trim().is_empty() {
        return false;
    }
    crate::automations::on_pc_notification(app_name.trim(), title.trim(), text.trim());
    forward_to_phones(app_name.trim(), title.trim(), text.trim())
}

/// Forwards a PC notification (`app_name`, `title`, `text`) to connected
/// phones when `forward_pc_notifications_to_phone` is enabled. Returns `true`
/// if the notification was queued for delivery.
#[cfg(any(windows, target_os = "linux", test))]
pub fn forward_to_phones(app_name: &str, title: &str, text: &str) -> bool {
    post_with(app_name, title, text, Vec::new(), None).is_some()
}

/// Like [`forward_to_phones`], for a notice that only confirms something
/// happened: it goes away again after `shown_for` (#705).
pub fn forward_briefly(app_name: &str, title: &str, text: &str, shown_for: std::time::Duration) {
    let Some(key) = post(app_name, title, text) else { return };
    if let Some(node) = core_host::node() {
        core_host::spawn(async move {
            tokio::time::sleep(shown_for).await;
            node.notification_removed(key).await;
        });
    }
}

/// A phone cleared one of this PC's forwarded notifications: it leaves the
/// PC's list too, so it doesn't come back when the phone reconnects (#705).
/// False for a key that isn't one of them.
pub fn dismiss(key: &str) -> bool {
    if !key.starts_with("pc:") {
        return false;
    }
    if let Some(node) = core_host::node() {
        let key = key.to_owned();
        core_host::spawn(async move { node.notification_removed(key).await });
    }
    true
}

/// Runs a phone-triggered action on a forwarded PC notification.
pub fn run_action(key: &str, action: &str, _reply: Option<&str>) -> Result<(), NotificationError> {
    if !key.starts_with("pc:") {
        return Err(NotificationError::NotFound);
    }
    match action {
        "pc:copy" => {
            let Some(text) = find_text(key) else {
                return Err(NotificationError::NotFound);
            };
            crate::platform::clipboard::write(&text).map_err(NotificationError::Failed)
        }
        "pc:mute" => crate::platform::audio::set_speaker_mute(true).map_err(NotificationError::Failed),
        "pc:pause_media" => crate::platform::media_sessions::command("", MediaAction::Pause, None)
            .map_err(|e| NotificationError::Failed(format!("{e:?}"))),
        "pc:lock" => crate::platform::shell::lock().map_err(NotificationError::Failed),
        id if id.starts_with("pc:toast:") => {
            let Some(url) = find_toast_url(key, id) else {
                return Err(NotificationError::Unsupported);
            };
            crate::links::open_here(&url).map_err(NotificationError::Failed)
        }
        id if id.starts_with("pc:rule:") => {
            let rule_id = id.trim_start_matches("pc:rule:");
            if crate::automations::run_rule_by_id(rule_id) {
                Ok(())
            } else {
                Err(NotificationError::NotFound)
            }
        }
        _ => Err(NotificationError::Unsupported),
    }
}

/// Sends a PC notification to the phones; its key, or `None` when it isn't sent.
fn post(app_name: &str, title: &str, text: &str) -> Option<String> {
    post_with(app_name, title, text, Vec::new(), None)
}

fn post_with(
    app_name: &str,
    title: &str,
    text: &str,
    actions: Vec<NotificationAction>,
    explicit_key: Option<String>,
) -> Option<String> {
    if !settings::forward_pc_notifications_to_phone() {
        return None;
    }
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let when_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0);
    let key = explicit_key.unwrap_or_else(|| format!("pc:win:{when_ms}:{seq}"));
    let notification = build_pc_notification_with_actions(&key, app_name, title, text, when_ms, actions)?;
    remember_text(&key, title, text);
    if let Some(node) = core_host::node() {
        core_host::spawn(async move {
            node.notification_posted(notification).await;
        });
    }
    Some(key)
}

/// Extracts `(title, body, actions)` from Windows toast XML.
#[cfg(any(windows, test))]
pub fn parse_windows_toast_xml(xml: &str) -> Option<(String, String, Vec<NotificationAction>)> {
    let mut texts = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<text") {
        let after_open = &rest[start..];
        let Some(gt) = after_open.find('>') else { break };
        let content_start = &after_open[gt + 1..];
        if after_open[..gt].ends_with('/') {
            rest = content_start;
            continue;
        }
        let Some(end) = content_start.find("</text>") else { break };
        let value = decode_xml_entities(&content_start[..end]).trim().to_owned();
        if !value.is_empty() {
            texts.push(value);
        }
        rest = &content_start[end + "</text>".len()..];
    }
    if texts.is_empty() {
        return None;
    }
    let title = texts.remove(0);
    let body = texts.join("\n");

    let mut actions = Vec::new();
    let mut act_rest = xml;
    while let Some(start) = act_rest.find("<action") {
        let after_open = &act_rest[start..];
        let Some(gt) = after_open.find('>') else { break };
        let tag = &after_open[..gt];
        if !tag.contains("activationType=\"system\"") && !tag.contains("activationType='system'") {
            let label = xml_attr(tag, "content").unwrap_or_default();
            let args = xml_attr(tag, "arguments").unwrap_or_default();
            let is_http = args.starts_with("https://") || args.starts_with("http://");
            if !label.is_empty() && is_http && actions.len() < 2 {
                let id = format!("pc:toast:{}", actions.len());
                actions.push(NotificationAction { id, title: label, reply: false });
            }
        }
        act_rest = &after_open[gt + 1..];
    }
    Some((title, body, actions))
}

#[cfg(any(windows, test))]
fn extract_windows_toast_urls(xml: &str) -> Vec<(String, String)> {
    let mut urls = Vec::new();
    let mut act_rest = xml;
    while let Some(start) = act_rest.find("<action") {
        let after_open = &act_rest[start..];
        let Some(gt) = after_open.find('>') else { break };
        let tag = &after_open[..gt];
        if !tag.contains("activationType=\"system\"") && !tag.contains("activationType='system'") {
            let label = xml_attr(tag, "content").unwrap_or_default();
            let args = xml_attr(tag, "arguments").unwrap_or_default();
            let is_http = args.starts_with("https://") || args.starts_with("http://");
            if !label.is_empty() && is_http && urls.len() < 2 {
                urls.push((format!("pc:toast:{}", urls.len()), args));
            }
        }
        act_rest = &after_open[gt + 1..];
    }
    urls
}

#[cfg(any(windows, test))]
fn xml_attr(tag: &str, attr: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(pos) = tag.find(&needle) {
            let val_start = &tag[pos + needle.len()..];
            if let Some(end) = val_start.find(quote) {
                return Some(decode_xml_entities(&val_start[..end]).trim().to_owned());
            }
        }
    }
    None
}

#[cfg(any(windows, test))]
fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#xA;", "\n")
        .replace("&#10;", "\n")
}

/// Formats a Windows `NotificationHandler.PrimaryId` into a clean display name.
#[cfg(any(windows, test))]
pub fn friendly_app_name(primary_id: &str) -> String {
    let trimmed = primary_id.trim();
    if trimmed.is_empty() {
        return "Windows".to_owned();
    }
    let no_aumid = trimmed.split('!').next().unwrap_or(trimmed);
    let file_part = no_aumid.rsplit(['\\', '/']).next().unwrap_or(no_aumid);
    let no_exe = file_part.strip_suffix(".exe").or_else(|| file_part.strip_suffix(".EXE")).unwrap_or(file_part);
    let last_seg = no_exe.rsplit('.').next().unwrap_or(no_exe);
    let clean = last_seg.strip_suffix("_8wekyb3d8bbwe").unwrap_or(last_seg);
    if clean.is_empty() { "Windows".to_owned() } else { clean.to_owned() }
}

/// Starts capturing Windows desktop notifications from `wpndatabase.db` (read-only).
#[cfg(windows)]
pub fn start_listener() {
    if cfg!(test) || !settings::forward_pc_notifications_to_phone() {
        return;
    }
    if let Some(thread) = LISTENER.get_or_init(|| {
        nectarlink_core::threads::spawn("pc-notifications", windows_monitor_loop)
            .map(|worker| worker.thread().clone())
    }) {
        thread.unpark();
    }
}

#[cfg(windows)]
fn windows_monitor_loop() {
    use rusqlite::{Connection, OpenFlags};
    use std::time::Duration;

    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else { return };
    let db_path = std::path::PathBuf::from(local_app_data).join(r"Microsoft\Windows\Notifications\wpndatabase.db");

    loop {
        while !settings::forward_pc_notifications_to_phone() {
            std::thread::park();
        }
        let Ok(conn) = Connection::open_with_flags(
            &db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        ) else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        let _ = conn.busy_timeout(Duration::from_millis(250));
        let mut last_order: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX([Order]), 0) FROM Notification WHERE Type = 'toast'",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let mut active_keys: HashMap<i64, String> = HashMap::new();

        while settings::forward_pc_notifications_to_phone() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT n.[Order], n.Id, COALESCE(h.PrimaryId, ''), CAST(n.Payload AS TEXT)
                 FROM Notification n
                 LEFT JOIN NotificationHandler h ON n.HandlerId = h.RecordId
                 WHERE n.Type = 'toast' AND n.[Order] > ?1
                 ORDER BY n.[Order] ASC",
            ) && let Ok(rows) = stmt.query_map([last_order], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            }) {
                for row in rows.flatten() {
                    let (order, win_id, primary_id, payload) = row;
                    last_order = last_order.max(order);
                    if is_blocked_self_source(&primary_id) {
                        continue;
                    }
                    let Some(xml) = payload else { continue };
                    let Some((title, body, actions)) = parse_windows_toast_xml(&xml) else {
                        continue;
                    };
                    let toast_urls = extract_windows_toast_urls(&xml);
                    let app = friendly_app_name(&primary_id);
                    if is_blocked_self_source(&app) {
                        continue;
                    }
                    crate::automations::on_pc_notification(&app, &title, &body);
                    let key = format!("pc:win:{win_id}");
                    for (action_id, url) in toast_urls {
                        remember_toast_url(&key, &action_id, &url);
                    }
                    if post_with(&app, &title, &body, actions, Some(key.clone())).is_some() {
                        active_keys.insert(win_id, key);
                    }
                }
            }

            if !active_keys.is_empty() {
                let mut gone = Vec::new();
                for (&win_id, key) in &active_keys {
                    let exists = conn
                        .query_row("SELECT 1 FROM Notification WHERE Id = ?1", [win_id], |_| Ok(()))
                        .is_ok();
                    if !exists {
                        gone.push((win_id, key.clone()));
                    }
                }
                for (win_id, key) in gone {
                    active_keys.remove(&win_id);
                    dismiss(&key);
                }
            }

            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

/// Deserializes a Freedesktop `org.freedesktop.Notifications.Notify` D-Bus method call
/// message into `(app_name, summary, body)`, preserving multi-line notification bodies.
#[cfg(target_os = "linux")]
pub fn extract_notify_call(msg: &zbus::message::Message) -> Option<(String, String, String)> {
    let header = msg.header();
    if header.message_type() != zbus::message::Type::MethodCall {
        return None;
    }
    if header.interface().map(|i| i.as_str()) != Some("org.freedesktop.Notifications") {
        return None;
    }
    if header.member().map(|m| m.as_str()) != Some("Notify") {
        return None;
    }
    type NotifyBody = (
        String,
        u32,
        String,
        String,
        String,
        Vec<String>,
        std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
        i32,
    );
    let (app_name, _replaces_id, _app_icon, summary, body, _actions, hints, _timeout) =
        msg.body().deserialize::<NotifyBody>().ok()?;
    if hints.contains_key("x-canonical-private-synchronous")
        || hints.get("transient").and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
    {
        return None;
    }
    let app_name = app_name.trim().to_string();
    let summary = summary.trim().to_string();
    let body = body.trim().to_string();
    if summary.is_empty() && body.is_empty() {
        return None;
    }
    Some((app_name, summary, body))
}

/// Starts a background listener for desktop notifications on Linux via `zbus`.
#[cfg(target_os = "linux")]
pub fn start_listener() {
    if cfg!(test) || !settings::forward_pc_notifications_to_phone() {
        return;
    }
    if let Some(thread) = LISTENER.get_or_init(|| {
        nectarlink_core::threads::spawn("pc-notifications", dbus_monitor_loop)
            .map(|worker| worker.thread().clone())
    }) {
        // The settings setter calls us on every enable. A wake just before
        // park leaves a token, so that transition can't be missed.
        thread.unpark();
    }
}

#[cfg(target_os = "linux")]
fn dbus_monitor_loop() {
    use std::time::Duration;

    loop {
        while !settings::forward_pc_notifications_to_phone() {
            std::thread::park();
        }

        let Ok(conn) = zbus::blocking::Connection::session() else {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };

        let rules = vec!["type='method_call',interface='org.freedesktop.Notifications',member='Notify'"];
        if conn
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus.Monitoring"),
                "BecomeMonitor",
                &(rules, 0u32),
            )
            .is_err()
        {
            std::thread::sleep(Duration::from_secs(5));
            continue;
        }

        for msg in zbus::blocking::MessageIterator::from(conn) {
            if !settings::forward_pc_notifications_to_phone() {
                break;
            }
            match msg {
                Ok(msg) => {
                    if let Some((app, title, body)) = extract_notify_call(&msg) {
                        let _ = forward_pc_toast(&app, &title, &body);
                    }
                }
                Err(_) => break,
            }
        }

        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_to_phones_respects_privacy_toggle() {
        // Default is false (privacy-first), so forward_to_phones is a no-op.
        assert!(!settings::forward_pc_notifications_to_phone());
        assert!(!forward_to_phones("Explorer", "Download complete", "report.pdf"));

        // Verify payload construction when enabled.
        let notif = build_pc_notification(
            "pc:win:1",
            "Task Watcher",
            "Build finished",
            "cargo test succeeded",
            1_700_000_000_000,
        )
        .expect("valid PC notification");
        assert_eq!(notif.app, "pc.windows");
        assert_eq!(notif.app_name, "Task Watcher");
        assert_eq!(notif.title.as_deref(), Some("Build finished"));
        assert_eq!(notif.text.as_deref(), Some("cargo test succeeded"));
    }

    #[test]
    fn blocks_self_source_notifications() {
        assert!(is_blocked_self_source("NectarLink"));
        assert!(is_blocked_self_source("nectarlink-desktop"));
        assert!(is_blocked_self_source("notify-send"));
        assert!(is_blocked_self_source(""));
        assert!(!is_blocked_self_source("Firefox"));
        assert!(!is_blocked_self_source("Signal Desktop"));
    }

    #[test]
    fn forward_pc_toast_ignores_self_and_empty() {
        assert!(!forward_pc_toast("NectarLink", "Connected", "Pixel 9"));
        assert!(!forward_pc_toast("Firefox", "   ", ""));
    }

    #[test]
    fn parses_windows_toast_xml_and_actions() {
        let xml = r#"<toast><visual><binding template="ToastGeneric"><text>Build &amp; Test</text><text>All 12 checks passed</text></binding></visual><actions><action content="Open Logs" arguments="https://github.com/thtbee/nectarlink"/><action content="Dismiss" arguments="dismiss" activationType="system"/></actions></toast>"#;
        let (title, body, actions) = parse_windows_toast_xml(xml).expect("parsed toast");
        assert_eq!(title, "Build & Test");
        assert_eq!(body, "All 12 checks passed");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Open Logs");
    }

    #[test]
    fn formats_friendly_app_names() {
        assert_eq!(friendly_app_name("Microsoft.Windows.Explorer"), "Explorer");
        assert_eq!(friendly_app_name(r"C:\Program Files\Slack\slack.exe"), "slack");
        assert_eq!(friendly_app_name("Microsoft.Todos_8wekyb3d8bbwe!App"), "Todos");
    }

    #[test]
    fn pc_notification_includes_default_pc_actions() {
        let notif = build_pc_notification_with_actions(
            "pc:win:99",
            "Slack",
            "Standup",
            "Starting in 5 minutes",
            1_700_000_000_000,
            Vec::new(),
        )
        .expect("notification");
        let ids: Vec<&str> = notif.actions.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["pc:copy", "pc:mute", "pc:pause_media"]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn extract_notify_call_preserves_multiline_body() {
        let hints: std::collections::HashMap<&str, zbus::zvariant::Value<'_>> =
            std::collections::HashMap::new();
        let actions: Vec<&str> = vec!["default", "Open"];
        let msg = zbus::message::Message::method_call("/org/freedesktop/Notifications", "Notify")
            .unwrap()
            .interface("org.freedesktop.Notifications")
            .unwrap()
            .destination("org.freedesktop.Notifications")
            .unwrap()
            .build(&(
                "Signal Desktop",
                0u32,
                "signal-desktop",
                "Alice",
                "Hey there!\nAre we still on for 7pm?\nLet me know.",
                actions,
                hints,
                -1i32,
            ))
            .unwrap();

        let extracted = extract_notify_call(&msg);
        assert_eq!(
            extracted,
            Some((
                "Signal Desktop".to_string(),
                "Alice".to_string(),
                "Hey there!\nAre we still on for 7pm?\nLet me know.".to_string(),
            ))
        );
    }
}
