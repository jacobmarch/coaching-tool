//! Global search (T26). One query over strategies, players, practice plans and match sessions.
//! Matching is a case-insensitive substring match. The query is bound as a parameter, and LIKE
//! wildcards in the user's text are escaped so they match literally.

use rusqlite::params;
use serde::Serialize;

use crate::error::CoreResult;
use crate::storage::Store;

pub const MAX_QUERY_CHARS: usize = 120;
pub const MAX_HITS: i64 = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    /// One of "strategy", "player", "practice" or "session".
    pub kind: String,
    pub id: String,
    pub title: String,
    pub detail: String,
}

/// Escapes `%`, `_` and the escape character itself for use with `LIKE ... ESCAPE '\'`.
pub fn like_pattern(query: &str) -> String {
    let mut out = String::from("%");
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

impl Store {
    /// Searches the four kinds. An empty query returns nothing rather than everything.
    pub fn global_search(&self, query: &str) -> CoreResult<Vec<SearchHit>> {
        let trimmed: String = query.trim().chars().take(MAX_QUERY_CHARS).collect();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        let pattern = like_pattern(&trimmed);
        let mut hits = Vec::new();

        let mut stmt = self.conn().prepare(
            "SELECT id, name, map || ' · ' || side FROM strategy
             WHERE name LIKE ?1 ESCAPE '\\' OR map LIKE ?1 ESCAPE '\\' OR objective LIKE ?1 ESCAPE '\\'
             ORDER BY updated_at_ms DESC, id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
            Ok(SearchHit {
                kind: "strategy".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: r.get(2)?,
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = self.conn().prepare(
            "SELECT id, display_name FROM player WHERE display_name LIKE ?1 ESCAPE '\\'
             ORDER BY display_name, id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
            Ok(SearchHit {
                kind: "player".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: "Player".into(),
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = self.conn().prepare(
            "SELECT id, title, COALESCE(played_on, 'Template') FROM practice_plan
             WHERE title LIKE ?1 ESCAPE '\\' ORDER BY is_template, played_on DESC, id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
            Ok(SearchHit {
                kind: "practice".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: r.get(2)?,
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = self.conn().prepare(
            "SELECT id, name, opponent || ' · ' || played_on FROM match_session
             WHERE name LIKE ?1 ESCAPE '\\' OR opponent LIKE ?1 ESCAPE '\\'
             ORDER BY played_on DESC, id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
            Ok(SearchHit {
                kind: "session".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: r.get(2)?,
            })
        })? {
            hits.push(row?);
        }
        Ok(hits)
    }
}

#[cfg(test)]
mod tests {
    use super::like_pattern;

    #[test]
    fn wildcards_match_literally() {
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
        assert_eq!(like_pattern("abc"), "%abc%");
    }
}
