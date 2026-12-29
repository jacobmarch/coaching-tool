//! Notes and ideas (T08). Bodies are stored and returned as plain text. Nothing renders them as HTML.
//! Edits are checked against the note's revision. Promoting an idea creates a strategy and keeps the
//! note as its source, so the reasoning is not lost.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::storage::Store;
use crate::strategy::{Side, Strategy, StrategyDraft};

const MAX_TAGS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteRow {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub links: Vec<(String, String)>,
    pub revision: i64,
    pub promoted_strategy_id: Option<String>,
    pub updated_at_ms: i64,
    pub archived: bool,
}

/// A note that links to a record, shown on that record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backlink {
    pub note_id: String,
    pub title: String,
    pub archived: bool,
}

pub(crate) fn clean_tags(raw: &[String]) -> CoreResult<Vec<String>> {
    if raw.len() > MAX_TAGS {
        return Err(CoreError::Validation {
            field: "tags",
            reason: format!("at most {MAX_TAGS} tags"),
        });
    }
    let mut out: Vec<String> = Vec::new();
    for t in raw {
        let t = t.trim().to_lowercase();
        if t.is_empty()
            || t.len() > 32
            || !t
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return Err(CoreError::Validation {
                field: "tags",
                reason: "tags are 1 to 32 letters, digits, - or _".into(),
            });
        }
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out.sort();
    Ok(out)
}

pub(crate) fn clean_text(field: &'static str, raw: &str, max: usize) -> CoreResult<String> {
    let t = raw.trim();
    if t.chars().count() > max {
        return Err(CoreError::Validation {
            field,
            reason: format!("longer than {max} characters"),
        });
    }
    Ok(t.to_owned())
}

/// Escapes LIKE wildcards so a search for "100%" matches that text and nothing wider.
fn like_pattern(q: &str) -> String {
    let escaped = q
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{}%", escaped.to_lowercase())
}

impl Store {
    fn note_row(&self, id: &str) -> CoreResult<NoteRow> {
        let (kind, title, body, revision, promoted, updated, archived): (String, String, String, i64, Option<String>, i64, Option<i64>) = self
            .conn()
            .prepare_cached(
                "SELECT kind, title, body, revision, promoted_strategy_id, updated_at_ms, archived_at_ms FROM note WHERE id = ?1",
            )?
            .query_row(
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "note" })?;
        let mut tags_stmt = self
            .conn()
            .prepare_cached("SELECT tag FROM note_tag WHERE note_id = ?1 ORDER BY tag")?;
        let tags = tags_stmt
            .query_map(params![id], |r| r.get(0))?
            .collect::<Result<Vec<String>, _>>()?;
        let mut links_stmt = self.conn().prepare_cached(
            "SELECT target_kind, target_id FROM note_link WHERE note_id = ?1 ORDER BY target_kind, target_id",
        )?;
        let links = links_stmt
            .query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<(String, String)>, _>>()?;
        Ok(NoteRow {
            id: id.to_owned(),
            kind,
            title,
            body,
            tags,
            links,
            revision,
            promoted_strategy_id: promoted,
            updated_at_ms: updated,
            archived: archived.is_some(),
        })
    }

    pub fn create_note(
        &mut self,
        kind: &str,
        title: &str,
        body: &str,
        tags: &[String],
        now_ms: i64,
    ) -> CoreResult<NoteRow> {
        if kind != "note" && kind != "idea" {
            return Err(CoreError::Validation {
                field: "kind",
                reason: "kind must be note or idea".into(),
            });
        }
        let title = clean_text("title", title, 200)?;
        if title.is_empty() {
            return Err(CoreError::Validation {
                field: "title",
                reason: "a title is required".into(),
            });
        }
        let body = clean_text("body", body, 20_000)?;
        let tags = clean_tags(tags)?;
        let id = new_opaque_id("note");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO note (id, kind, title, body, revision, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
            params![id, kind, title, body, now_ms],
        )?;
        for t in &tags {
            tx.execute(
                "INSERT INTO note_tag (note_id, tag) VALUES (?1, ?2)",
                params![id, t],
            )?;
        }
        tx.commit()?;
        self.note_row(&id)
    }

    /// Edits a note. The revision must match, so an edit from a stale screen is refused.
    pub fn update_note(
        &mut self,
        id: &str,
        expected_revision: i64,
        title: &str,
        body: &str,
        tags: &[String],
        now_ms: i64,
    ) -> CoreResult<NoteRow> {
        let title = clean_text("title", title, 200)?;
        if title.is_empty() {
            return Err(CoreError::Validation {
                field: "title",
                reason: "a title is required".into(),
            });
        }
        let body = clean_text("body", body, 20_000)?;
        let tags = clean_tags(tags)?;
        let tx = self.conn_mut().transaction()?;
        let actual: i64 = tx
            .query_row(
                "SELECT revision FROM note WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "note" })?;
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        tx.execute(
            "UPDATE note SET title = ?2, body = ?3, revision = revision + 1, updated_at_ms = ?4 WHERE id = ?1",
            params![id, title, body, now_ms],
        )?;
        tx.execute("DELETE FROM note_tag WHERE note_id = ?1", params![id])?;
        for t in &tags {
            tx.execute(
                "INSERT INTO note_tag (note_id, tag) VALUES (?1, ?2)",
                params![id, t],
            )?;
        }
        tx.commit()?;
        self.note_row(id)
    }

    /// Links a note to a strategy, player or match map. The target must exist.
    pub fn link_note(
        &mut self,
        id: &str,
        target_kind: &str,
        target_id: &str,
    ) -> CoreResult<NoteRow> {
        let table = match target_kind {
            "strategy" => "strategy",
            "player" => "player",
            "match_map" => "match_map",
            _ => {
                return Err(CoreError::Validation {
                    field: "targetKind",
                    reason: "unknown link type".into(),
                });
            }
        };
        let exists: bool = self
            .conn()
            .query_row(
                &format!("SELECT 1 FROM {table} WHERE id = ?1"),
                params![target_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            return Err(CoreError::NotFound {
                entity: "link target",
            });
        }
        self.conn().execute(
            "INSERT OR IGNORE INTO note_link (note_id, target_kind, target_id) VALUES (?1, ?2, ?3)",
            params![id, target_kind, target_id],
        )?;
        self.note_row(id)
    }

    /// Archives a note. Its links are kept, so restoring it brings them back.
    pub fn archive_note(&mut self, id: &str, now_ms: i64) -> CoreResult<NoteRow> {
        let changed = self.conn().execute(
            "UPDATE note SET archived_at_ms = ?2, updated_at_ms = ?2 WHERE id = ?1 AND archived_at_ms IS NULL",
            params![id, now_ms],
        )?;
        if changed == 0 {
            // Either missing, or already archived.
            self.note_row(id)?;
        }
        self.note_row(id)
    }

    pub fn restore_note(&mut self, id: &str, now_ms: i64) -> CoreResult<NoteRow> {
        self.conn().execute(
            "UPDATE note SET archived_at_ms = NULL, updated_at_ms = ?2 WHERE id = ?1",
            params![id, now_ms],
        )?;
        self.note_row(id)
    }

    /// Notes that link to a record. Archived notes are included and marked, so the coach can see them.
    pub fn backlinks(&self, target_kind: &str, target_id: &str) -> CoreResult<Vec<Backlink>> {
        let mut stmt = self.conn().prepare(
            "SELECT n.id, n.title, n.archived_at_ms FROM note_link l JOIN note n ON n.id = l.note_id
             WHERE l.target_kind = ?1 AND l.target_id = ?2 ORDER BY n.title, n.id",
        )?;
        let rows = stmt
            .query_map(params![target_kind, target_id], |r| {
                Ok(Backlink {
                    note_id: r.get(0)?,
                    title: r.get(1)?,
                    archived: r.get::<_, Option<i64>>(2)?.is_some(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Notes and ideas, newest first. `query` matches title or body, case-insensitively. `tag` is exact.
    /// Archived notes are left out unless `include_archived` is set.
    pub fn list_notes(&self, query: Option<&str>, tag: Option<&str>) -> CoreResult<Vec<NoteRow>> {
        self.list_notes_filtered(query, tag, false)
    }

    pub fn list_notes_filtered(
        &self,
        query: Option<&str>,
        tag: Option<&str>,
        include_archived: bool,
    ) -> CoreResult<Vec<NoteRow>> {
        self.list_notes_page(query, tag, include_archived, None)
    }

    /// Lists one page of notes, newest first. The search and tag filters run in SQL, so a page
    /// is taken from every matching note, not only the notes already loaded.
    pub fn list_notes_page(
        &self,
        query: Option<&str>,
        tag: Option<&str>,
        include_archived: bool,
        page: Option<(i64, i64)>,
    ) -> CoreResult<Vec<NoteRow>> {
        let mut sql = String::from("SELECT id FROM note WHERE 1 = 1");
        if !include_archived {
            sql.push_str(" AND archived_at_ms IS NULL");
        }
        let mut args: Vec<String> = Vec::new();
        if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
            args.push(like_pattern(q));
            sql.push_str(&format!(
                " AND (lower(title) LIKE ?{n} ESCAPE '\\' OR lower(body) LIKE ?{n} ESCAPE '\\')",
                n = args.len()
            ));
        }
        if let Some(t) = tag
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
        {
            args.push(t);
            sql.push_str(&format!(
                " AND id IN (SELECT note_id FROM note_tag WHERE tag = ?{})",
                args.len()
            ));
        }
        sql.push_str(" ORDER BY updated_at_ms DESC, id");
        if let Some((limit, offset)) = page {
            sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));
        }
        let mut stmt = self.conn().prepare(&sql)?;
        let ids = stmt
            .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                r.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        ids.iter().map(|id| self.note_row(id)).collect()
    }

    /// Promotes an idea to a strategy. The note stays as the source, linked to the strategy, and an
    /// idea can be promoted once.
    pub fn promote_idea(
        &mut self,
        id: &str,
        map: &str,
        side: Side,
        now_ms: i64,
    ) -> CoreResult<Strategy> {
        let note = self.note_row(id)?;
        if note.kind != "idea" {
            return Err(CoreError::Validation {
                field: "kind",
                reason: "only an idea can be promoted".into(),
            });
        }
        if note.promoted_strategy_id.is_some() {
            return Err(CoreError::Validation {
                field: "kind",
                reason: "this idea was already promoted".into(),
            });
        }
        let draft = StrategyDraft {
            name: note.title.clone(),
            map: map.to_owned(),
            side,
            objective: String::new(),
            note_markdown: note.body.clone(),
        };
        let strategy = self.create_strategy(draft, now_ms)?;
        self.conn().execute(
            "UPDATE note SET promoted_strategy_id = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![id, strategy.summary.id.as_str(), now_ms],
        )?;
        Ok(strategy)
    }
}
