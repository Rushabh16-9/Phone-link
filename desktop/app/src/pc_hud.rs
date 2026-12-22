// SPDX-License-Identifier: GPL-3.0-or-later
//! Live PC System HUD & Window Controller: exposes CPU/RAM/battery/uptime
//! metrics and visible desktop windows so a paired phone can monitor or
//! focus/minimize/close PC windows.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcHudSnapshot {
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    pub memory_percent: u8,
    pub uptime_secs: u64,
    pub battery_percent: Option<u8>,
    pub ac_power: Option<bool>,
    pub windows: Vec<DesktopWindowInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopWindowInfo {
    pub id: isize,
    pub title: String,
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn snapshot(max_windows: usize) -> PcHudSnapshot {
    use windows::Win32::System::{
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
    };

    let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: `mem.dwLength` is initialized to the struct size.
    let (memory_total_mb, memory_used_mb, memory_percent) = if unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok() {
        let total = mem.ullTotalPhys / (1024 * 1024);
        let avail = mem.ullAvailPhys / (1024 * 1024);
        (total, total.saturating_sub(avail), mem.dwMemoryLoad.min(100) as u8)
    } else {
        (0, 0, 0)
    };

    // SAFETY: `GetTickCount64` has no preconditions.
    let uptime_secs = unsafe { GetTickCount64() } / 1000;

    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: `power` is a valid out-pointer.
    let (battery_percent, ac_power) = if unsafe { GetSystemPowerStatus(&mut power) }.is_ok() {
        let pct = (power.BatteryLifePercent <= 100).then_some(power.BatteryLifePercent);
        let ac = match power.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        };
        (pct, ac)
    } else {
        (None, None)
    };

    PcHudSnapshot {
        memory_used_mb,
        memory_total_mb,
        memory_percent,
        uptime_secs,
        battery_percent,
        ac_power,
        windows: list_visible_windows(max_windows),
    }
}

#[cfg(not(windows))]
pub fn snapshot(_max_windows: usize) -> PcHudSnapshot {
    PcHudSnapshot {
        memory_used_mb: 0,
        memory_total_mb: 0,
        memory_percent: 0,
        uptime_secs: 0,
        battery_percent: None,
        ac_power: None,
        windows: Vec::new(),
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn list_visible_windows(max: usize) -> Vec<DesktopWindowInfo> {
    use windows::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible},
    };
    use windows::core::BOOL;

    struct State {
        out: Vec<DesktopWindowInfo>,
        max: usize,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` points to `State` for the duration of `EnumWindows`.
        let state = unsafe { &mut *(lparam.0 as *mut State) };
        if state.out.len() >= state.max {
            return BOOL(0);
        }
        // SAFETY: valid HWND from `EnumWindows`.
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return BOOL(1);
        }
        // SAFETY: valid HWND.
        let len = unsafe { GetWindowTextLengthW(hwnd) };
        if len <= 0 {
            return BOOL(1);
        }
        let mut buf = vec![0u16; (len as usize) + 1];
        // SAFETY: `buf` is sized for `len + 1`.
        let read = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if read > 0 {
            let title = String::from_utf16_lossy(&buf[..read as usize]).trim().to_owned();
            if !title.is_empty() && title != "Program Manager" {
                state.out.push(DesktopWindowInfo { id: hwnd.0 as isize, title });
            }
        }
        BOOL(1)
    }

    let mut state = State { out: Vec::new(), max };
    // SAFETY: `cb` and `&mut state` remain valid for the synchronous `EnumWindows` call.
    let _ = unsafe { EnumWindows(Some(cb), LPARAM(&mut state as *mut State as isize)) };
    state.out
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn control_window(id: isize, action: &str) -> Result<(), String> {
    use windows::Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            IsWindow, PostMessageW, SW_MINIMIZE, SW_RESTORE, SetForegroundWindow, ShowWindow, WM_CLOSE,
        },
    };
    let hwnd = HWND(id as *mut core::ffi::c_void);
    // SAFETY: checking `IsWindow` before operating on `hwnd`.
    if !unsafe { IsWindow(Some(hwnd)) }.as_bool() {
        return Err("window not found".into());
    }
    match action {
        "focus" => unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
            Ok(())
        },
        "minimize" => unsafe {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            Ok(())
        },
        "close" => unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|e| e.to_string()) },
        _ => Err("unsupported window action".into()),
    }
}

#[cfg(not(windows))]
pub fn control_window(_id: isize, _action: &str) -> Result<(), String> {
    Err("window control requires Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_returns_valid_memory_bounds() {
        let snap = snapshot(10);
        assert!(snap.memory_percent <= 100);
        assert!(snap.windows.len() <= 10);
    }
}
