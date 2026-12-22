// SPDX-License-Identifier: GPL-3.0-or-later
//! Call screening & quick-reject SMS templates for incoming phone calls on PC.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickRejectTemplate {
    pub id: String,
    pub label: String,
    pub message: String,
}

pub fn default_templates() -> Vec<QuickRejectTemplate> {
    vec![
        QuickRejectTemplate {
            id: "meeting".into(),
            label: "In a meeting".into(),
            message: "I'm in a meeting right now — I'll call you back soon.".into(),
        },
        QuickRejectTemplate {
            id: "driving".into(),
            label: "Driving".into(),
            message: "I'm driving right now and will get back to you shortly.".into(),
        },
        QuickRejectTemplate {
            id: "text_me".into(),
            label: "Text instead".into(),
            message: "Can't talk at the moment. Could you send a text?".into(),
        },
    ]
}

pub fn resolve_template_message(id: &str) -> Option<String> {
    default_templates().into_iter().find(|t| t.id == id).map(|t| t.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_reject_templates_resolve() {
        let all = default_templates();
        assert_eq!(all.len(), 3);
        assert!(resolve_template_message("meeting").is_some());
        assert!(resolve_template_message("unknown").is_none());
    }
}
