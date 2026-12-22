// SPDX-License-Identifier: GPL-3.0-or-later
//! Smart unified local search across timeline, notifications, messages, and scratchpad.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchSource {
    Timeline,
    Notification,
    Message,
    Scratchpad,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub source: SearchSource,
    pub title: String,
    pub snippet: String,
    pub timestamp: u64,
    pub score: u32,
}

pub fn score_match(query_lower: &str, title: &str, body: &str) -> u32 {
    if query_lower.is_empty() {
        return 1;
    }
    let t = title.to_lowercase();
    let b = body.to_lowercase();
    let mut score = 0;
    if t == query_lower {
        score += 100;
    } else if t.contains(query_lower) {
        score += 50;
    }
    if b.contains(query_lower) {
        score += 20;
    }
    score
}

pub fn rank_hits(mut hits: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    hits.retain(|h| h.score > 0);
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| b.timestamp.cmp(&a.timestamp)));
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_title_matches_above_body_matches() {
        let hits = vec![
            SearchHit {
                source: SearchSource::Message,
                title: "Alex".into(),
                snippet: "Check the invoice PDF".into(),
                timestamp: 100,
                score: score_match("invoice", "Alex", "Check the invoice PDF"),
            },
            SearchHit {
                source: SearchSource::Scratchpad,
                title: "Invoice".into(),
                snippet: "Paid".into(),
                timestamp: 50,
                score: score_match("invoice", "Invoice", "Paid"),
            },
        ];
        let ranked = rank_hits(hits, 10);
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].source, SearchSource::Scratchpad);
    }
}
