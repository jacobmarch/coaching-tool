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
    /// One of "strategy", "player", "practice", "session", "note" or "observation".
    pub kind: String,
    pub id: String,
    pub title: String,
    pub detail: String,
    /// Where the record lives: "Personal library", "Roster" or a team name.
    pub scope: String,
}

/// Which part of the workspace a search covers.
///
/// `Personal` keeps records with no team (strategies, notes-free sessions and plans). `Team` keeps
/// sessions and plans of that team and players on its rosters. Strategies have no team, so a team
/// scope leaves them out. That is a deliberate choice recorded in DECISIONS.md (D021).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchScope {
    All,
    Personal,
    Team(String),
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
    /// Searches the four kinds within a scope. An empty query returns nothing rather than everything.
    pub fn global_search(&self, query: &str, scope: &SearchScope) -> CoreResult<Vec<SearchHit>> {
        let trimmed: String = query.trim().chars().take(MAX_QUERY_CHARS).collect();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }
        if let SearchScope::Team(id) = scope
            && !self.exists_team(id)?
        {
            return Err(crate::error::CoreError::NotFound { entity: "team" });
        }
        let pattern = like_pattern(&trimmed);
        // Team filter for sessions and plans. Empty string means no team filter in SQL.
        let (mode, team): (&str, String) = match scope {
            SearchScope::All => ("all", String::new()),
            SearchScope::Personal => ("personal", String::new()),
            SearchScope::Team(id) => ("team", id.clone()),
        };
        let mut hits = Vec::new();

        // Strategies are personal. They appear in All and Personal, never in a team scope.
        if mode != "team" {
            let mut stmt = self.conn().prepare(
                "SELECT id, name, map || ' · ' || side FROM strategy
                 WHERE (name LIKE ?1 ESCAPE '\\' OR map LIKE ?1 ESCAPE '\\' OR objective LIKE ?1 ESCAPE '\\')
                 ORDER BY updated_at_ms DESC, id LIMIT ?2",
            )?;
            for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
                Ok(SearchHit {
                    kind: "strategy".into(),
                    id: r.get(0)?,
                    title: r.get(1)?,
                    detail: r.get(2)?,
                    scope: "Personal library".into(),
                })
            })? {
                hits.push(row?);
            }
        }

        // Notes and observations have no team, so they follow the strategies: personal scopes only.
        // A note matches on its title, body or one of its tags. Archived notes are left out.
        if mode != "team" {
            let mut stmt = self.conn().prepare(
                "SELECT n.id, n.title, n.kind FROM note n
                 WHERE n.archived_at_ms IS NULL
                   AND (n.title LIKE ?1 ESCAPE '\\' OR n.body LIKE ?1 ESCAPE '\\'
                        OR EXISTS (SELECT 1 FROM note_tag t WHERE t.note_id = n.id AND t.tag LIKE ?1 ESCAPE '\\'))
                 ORDER BY n.updated_at_ms DESC, n.id LIMIT ?2",
            )?;
            for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
                let kind: String = r.get(2)?;
                Ok(SearchHit {
                    kind: "note".into(),
                    id: r.get(0)?,
                    title: r.get(1)?,
                    detail: if kind == "idea" {
                        "Idea".into()
                    } else {
                        "Note".into()
                    },
                    scope: "Personal library".into(),
                })
            })? {
                hits.push(row?);
            }

            let mut stmt = self.conn().prepare(
                "SELECT o.id, o.title, o.category FROM observation o
                 WHERE o.title LIKE ?1 ESCAPE '\\' OR o.detail LIKE ?1 ESCAPE '\\'
                    OR EXISTS (SELECT 1 FROM observation_tag t WHERE t.observation_id = o.id AND t.tag LIKE ?1 ESCAPE '\\')
                 ORDER BY o.id LIMIT ?2",
            )?;
            for row in stmt.query_map(params![pattern, MAX_HITS], |r| {
                Ok(SearchHit {
                    kind: "observation".into(),
                    id: r.get(0)?,
                    title: r.get(1)?,
                    detail: r.get::<_, String>(2)?.replace('_', " "),
                    scope: "Personal library".into(),
                })
            })? {
                hits.push(row?);
            }
        }

        // Players: in a team scope, only players on that team's rosters. Otherwise all players.
        let player_sql = if mode == "team" {
            "SELECT DISTINCT p.id, p.display_name FROM player p
             JOIN membership m ON m.player_id = p.id
             JOIN season se ON se.id = m.season_id
             WHERE p.display_name LIKE ?1 ESCAPE '\\' AND se.team_id = ?3
             ORDER BY p.display_name, p.id LIMIT ?2"
        } else {
            "SELECT id, display_name FROM player WHERE display_name LIKE ?1 ESCAPE '\\'
             ORDER BY display_name, id LIMIT ?2"
        };
        let mut stmt = self.conn().prepare(player_sql)?;
        let player_rows = if mode == "team" {
            stmt.query_map(params![pattern, MAX_HITS, team], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map(params![pattern, MAX_HITS], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        for (id, name) in player_rows {
            hits.push(SearchHit {
                kind: "player".into(),
                id,
                title: name,
                detail: "Player".into(),
                scope: "Roster".into(),
            });
        }

        // Practice plans and sessions use their team when they have one.
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.title, COALESCE(p.played_on, 'Template'), COALESCE(t.name, 'Personal library')
             FROM practice_plan p LEFT JOIN team t ON t.id = p.team_id
             WHERE p.title LIKE ?1 ESCAPE '\\'
               AND (?3 = 'all' OR (?3 = 'personal' AND p.team_id IS NULL) OR (?3 = 'team' AND p.team_id = ?4))
             ORDER BY p.is_template, p.played_on DESC, p.id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS, mode, team], |r| {
            Ok(SearchHit {
                kind: "practice".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: r.get(2)?,
                scope: r.get(3)?,
            })
        })? {
            hits.push(row?);
        }

        let mut stmt = self.conn().prepare(
            "SELECT m.id, m.name, m.opponent || ' · ' || m.played_on, COALESCE(t.name, 'Personal library')
             FROM match_session m LEFT JOIN team t ON t.id = m.team_id
             WHERE (m.name LIKE ?1 ESCAPE '\\' OR m.opponent LIKE ?1 ESCAPE '\\')
               AND (?3 = 'all' OR (?3 = 'personal' AND m.team_id IS NULL) OR (?3 = 'team' AND m.team_id = ?4))
             ORDER BY m.played_on DESC, m.id LIMIT ?2",
        )?;
        for row in stmt.query_map(params![pattern, MAX_HITS, mode, team], |r| {
            Ok(SearchHit {
                kind: "session".into(),
                id: r.get(0)?,
                title: r.get(1)?,
                detail: r.get(2)?,
                scope: r.get(3)?,
            })
        })? {
            hits.push(row?);
        }
        Ok(hits)
    }

    fn exists_team(&self, id: &str) -> CoreResult<bool> {
        self.exists("SELECT 1 FROM team WHERE id = ?1", id)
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
