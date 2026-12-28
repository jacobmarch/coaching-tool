//! Entering and importing agents and abilities as text (T13).
//!
//! An agent is one identity (name and role). What is known about it per patch lives in
//! `agent_patch` (patch, source, confidence), and its abilities are per patch too. A newer patch
//! therefore adds records; it never rewrites an older one, and published compositions keep the
//! patch they were built on.
//!
//! Lines:
//! - `Name | role | patch | source | confidence`
//! - `ability | Agent | patch | slot | Ability name | range | radius | duration`
//!   Range, radius and duration are optional and default to `unknown`.
//!   Imported abilities are stored unverified.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::roster::validate_name;
use crate::storage::Store;

const ROLES: [&str; 4] = ["duelist", "initiator", "controller", "sentinel"];
const CONFIDENCE: [&str; 4] = ["high", "medium", "low", "unknown"];
const SLOTS: [&str; 4] = ["C", "Q", "E", "X"];
const MAX_LINES: usize = 500;
const MAX_SOURCE: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportLine {
    Agent {
        name: String,
        role: String,
        patch: String,
        source: String,
        confidence: String,
    },
    Ability {
        agent: String,
        patch: String,
        slot: String,
        name: String,
        range: String,
        radius: String,
        duration: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineProblem {
    pub line: usize,
    pub reason: String,
}

#[derive(Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub added: Vec<String>,
    pub rejected: Vec<LineProblem>,
}

/// A parsed line with its line number in the pasted text.
pub type NumberedLine = (usize, ImportLine);

/// Parses the text, keeping good lines and reporting bad ones with their line number.
pub fn parse_lines(text: &str) -> CoreResult<(Vec<NumberedLine>, Vec<LineProblem>)> {
    if text.lines().count() > MAX_LINES {
        return Err(CoreError::Validation {
            field: "agents",
            reason: format!("import at most {MAX_LINES} lines at a time"),
        });
    }
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let line = idx + 1;
        match parse_one(trimmed) {
            Ok(parsed) => ok.push((line, parsed)),
            Err(reason) => bad.push(LineProblem { line, reason }),
        }
    }
    Ok((ok, bad))
}

fn text_field(field: &'static str, raw: &str, max: usize) -> Result<String, String> {
    let t = raw.trim();
    if t.is_empty() || t.chars().count() > max {
        return Err(format!(
            "the {field} is missing or longer than {max} characters"
        ));
    }
    Ok(t.to_owned())
}

fn parse_one(line: &str) -> Result<ImportLine, String> {
    let fields: Vec<&str> = line.split('|').map(str::trim).collect();
    if fields[0].eq_ignore_ascii_case("ability") {
        return parse_ability(&fields[1..]);
    }
    if fields.len() != 5 {
        return Err(
            "expected five fields: name | role | patch | source | confidence, or ability | ..."
                .into(),
        );
    }
    let name = validate_name("agent", fields[0])
        .map_err(|_| "the agent name is missing or too long".to_string())?;
    let role = fields[1].to_ascii_lowercase();
    if !ROLES.contains(&role.as_str()) {
        return Err("role must be duelist, initiator, controller or sentinel".into());
    }
    let patch = text_field("patch", fields[2], 64)?;
    let source = text_field("source", fields[3], MAX_SOURCE)
        .map_err(|_| "the source is missing; say where the information came from".to_string())?;
    let confidence = fields[4].to_ascii_lowercase();
    if !CONFIDENCE.contains(&confidence.as_str()) {
        return Err("confidence must be high, medium, low or unknown".into());
    }
    Ok(ImportLine::Agent {
        name,
        role,
        patch,
        source,
        confidence,
    })
}

fn parse_ability(f: &[&str]) -> Result<ImportLine, String> {
    if f.len() != 4 && f.len() != 7 {
        return Err(format!(
            "ability lines need 4 fields (agent | patch | slot | name) or 7 with range | radius | duration; this line has {}",
            f.len() + 1
        ));
    }
    let agent = validate_name("agent", f[0])
        .map_err(|_| "the agent name is missing or too long".to_string())?;
    let patch = text_field("patch", f[1], 64)?;
    let slot = f[2].to_ascii_uppercase();
    if !SLOTS.contains(&slot.as_str()) {
        return Err("slot must be C, Q, E or X".into());
    }
    let name = text_field("ability name", f[3], 64)?;
    let (range, radius, duration) = if f.len() == 7 {
        let value = |raw: &str| {
            if raw.is_empty() {
                "unknown".to_owned()
            } else {
                raw.to_owned()
            }
        };
        (value(f[4]), value(f[5]), value(f[6]))
    } else {
        ("unknown".into(), "unknown".into(), "unknown".into())
    };
    Ok(ImportLine::Ability {
        agent,
        patch,
        slot,
        name,
        range,
        radius,
        duration,
    })
}

impl Store {
    /// Applies the valid lines in one transaction. Nothing already recorded is overwritten:
    /// a repeated (agent, patch) pair is rejected, and a role that differs from the catalog is
    /// rejected. A newer patch is a new (agent, patch) record and leaves older records alone.
    pub fn import_agent_lines(
        &mut self,
        lines: &[(usize, ImportLine)],
        bad: Vec<LineProblem>,
    ) -> CoreResult<ImportReport> {
        let mut report = ImportReport {
            added: Vec::new(),
            rejected: bad,
        };
        let tx = self.conn_mut().transaction()?;
        for (line, item) in lines {
            let result = match item {
                ImportLine::Agent {
                    name,
                    role,
                    patch,
                    source,
                    confidence,
                } => apply_agent(&tx, name, role, patch, source, confidence).map(|()| name.clone()),
                ImportLine::Ability {
                    agent,
                    patch,
                    slot,
                    name,
                    range,
                    radius,
                    duration,
                } => apply_ability(&tx, agent, patch, slot, name, range, radius, duration)
                    .map(|()| format!("{agent} {slot}")),
            };
            match result {
                Ok(label) => report.added.push(label),
                Err(reason) => report.rejected.push(LineProblem {
                    line: *line,
                    reason,
                }),
            }
        }
        tx.commit()?;
        Ok(report)
    }
}

fn find_agent(
    tx: &rusqlite::Transaction,
    name: &str,
) -> rusqlite::Result<Option<(String, String)>> {
    tx.query_row(
        "SELECT id, role FROM agent WHERE name = ?1 COLLATE NOCASE",
        params![name],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
}

fn find_or_add_patch(tx: &rusqlite::Transaction, label: &str) -> rusqlite::Result<String> {
    if let Some(id) = tx
        .query_row(
            "SELECT id FROM patch WHERE label = ?1",
            params![label],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    let id = new_opaque_id("pat");
    tx.execute(
        "INSERT INTO patch (id, label) VALUES (?1, ?2)",
        params![id, label],
    )?;
    Ok(id)
}

fn db_reason(e: rusqlite::Error) -> String {
    format!("could not be stored: {e}")
}

fn apply_agent(
    tx: &rusqlite::Transaction,
    name: &str,
    role: &str,
    patch: &str,
    source: &str,
    confidence: &str,
) -> Result<(), String> {
    let agent_id = match find_agent(tx, name).map_err(db_reason)? {
        Some((id, existing_role)) => {
            if existing_role != role {
                return Err(format!(
                    "{name} is catalogued as {existing_role}, not {role}"
                ));
            }
            id
        }
        None => {
            let id = new_opaque_id("agt");
            tx.execute(
                "INSERT INTO agent (id, name, role) VALUES (?1, ?2, ?3)",
                params![id, name, role],
            )
            .map_err(db_reason)?;
            id
        }
    };
    let patch_id = find_or_add_patch(tx, patch).map_err(db_reason)?;
    let already: bool = tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM agent_patch WHERE agent_id = ?1 AND patch_id = ?2)",
            params![agent_id, patch_id],
            |r| r.get(0),
        )
        .map_err(db_reason)?;
    if already {
        return Err(format!(
            "{name} is already recorded for patch {patch}; add a newer patch instead"
        ));
    }
    tx.execute(
        "INSERT INTO agent_patch (agent_id, patch_id, source, confidence) VALUES (?1, ?2, ?3, ?4)",
        params![agent_id, patch_id, source, confidence],
    )
    .map_err(db_reason)?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_ability(
    tx: &rusqlite::Transaction,
    agent: &str,
    patch: &str,
    slot: &str,
    name: &str,
    range: &str,
    radius: &str,
    duration: &str,
) -> Result<(), String> {
    let (agent_id, _) = find_agent(tx, agent)
        .map_err(db_reason)?
        .ok_or_else(|| format!("{agent} is not in the catalog; add the agent line first"))?;
    let patch_id: String = tx
        .query_row(
            "SELECT id FROM patch WHERE label = ?1",
            params![patch],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_reason)?
        .ok_or_else(|| format!("{agent} has no record for patch {patch}"))?;
    let has_record: bool = tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM agent_patch WHERE agent_id = ?1 AND patch_id = ?2)",
            params![agent_id, patch_id],
            |r| r.get(0),
        )
        .map_err(db_reason)?;
    if !has_record {
        return Err(format!("{agent} has no record for patch {patch}"));
    }
    let taken: bool = tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM ability WHERE agent_id = ?1 AND patch_id = ?2 AND slot = ?3)",
            params![agent_id, patch_id, slot],
            |r| r.get(0),
        )
        .map_err(db_reason)?;
    if taken {
        return Err(format!(
            "{agent} {slot} is already entered for patch {patch}"
        ));
    }
    tx.execute(
        "INSERT INTO ability (id, agent_id, patch_id, slot, name, verified, range_text, radius_text, duration_text)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8)",
        params![new_opaque_id("abl"), agent_id, patch_id, slot, name, range, radius, duration],
    )
    .map_err(db_reason)?;
    Ok(())
}

/// Fixes a typo in an agent's name. Published compositions refer to agents by ID and keep their
/// own version snapshots, so a rename does not change them.
pub fn rename_agent(store: &mut Store, agent_id: &str, new_name: &str) -> CoreResult<()> {
    let name = validate_name("agent", new_name)?;
    let changed = store.conn().execute(
        "UPDATE agent SET name = ?2 WHERE id = ?1",
        params![agent_id, name],
    );
    match changed {
        Ok(0) => Err(CoreError::NotFound { entity: "agent" }),
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(_, _)) => Err(CoreError::Validation {
            field: "agent",
            reason: "another agent already has that name".into(),
        }),
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agent_and_ability_lines() {
        let text = "# c\nZed | duelist | 9.10 | coach notes | medium\nability | Zed | 9.10 | q | Dash | unknown | unknown | unknown\nability | Zed | 9.10 | c | Smoke\nbad | line\n";
        let (ok, bad) = parse_lines(text).unwrap();
        assert_eq!(ok.len(), 3);
        assert!(matches!(&ok[1].1, ImportLine::Ability { slot, .. } if slot == "Q"));
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].line, 5);
    }
}
