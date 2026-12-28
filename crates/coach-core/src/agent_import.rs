//! Entering and importing agents as text (T13). Each line is one agent with the patch it applies
//! to, where the information came from, and how confident the coach is in it. Ability ranges are
//! not stored here: they stay unknown until a source is recorded.

use rusqlite::params;

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::roster::validate_name;
use crate::storage::Store;

const ROLES: [&str; 4] = ["duelist", "initiator", "controller", "sentinel"];
const CONFIDENCE: [&str; 4] = ["high", "medium", "low", "unknown"];
const MAX_LINES: usize = 500;
const MAX_SOURCE: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentLine {
    pub name: String,
    pub role: String,
    pub patch_label: String,
    pub source: String,
    pub confidence: String,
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

/// Format, one agent per line:
/// `Name | role | patch | source | confidence`
/// Blank lines and lines starting with `#` are ignored.
pub fn parse_agent_lines(text: &str) -> CoreResult<(Vec<AgentLine>, Vec<LineProblem>)> {
    let count = text.lines().count();
    if count > MAX_LINES {
        return Err(CoreError::Validation {
            field: "agents",
            reason: format!("import at most {MAX_LINES} lines at a time"),
        });
    }
    let mut ok = Vec::new();
    let mut bad = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match parse_one(trimmed) {
            Ok(agent) => ok.push(agent),
            Err(reason) => bad.push(LineProblem { line, reason }),
        }
    }
    Ok((ok, bad))
}

fn parse_one(line: &str) -> Result<AgentLine, String> {
    let fields: Vec<&str> = line.split('|').map(str::trim).collect();
    if fields.len() != 5 {
        return Err("expected five fields: name | role | patch | source | confidence".into());
    }
    let name = validate_name("agent", fields[0])
        .map_err(|_| "the agent name is missing or too long".to_string())?;
    let role = fields[1].to_ascii_lowercase();
    if !ROLES.contains(&role.as_str()) {
        return Err("role must be duelist, initiator, controller or sentinel".into());
    }
    if fields[2].is_empty() || fields[2].chars().count() > 64 {
        return Err("the patch is missing or too long".into());
    }
    if fields[3].is_empty() || fields[3].chars().count() > MAX_SOURCE {
        return Err("the source is missing; say where the information came from".into());
    }
    let confidence = fields[4].to_ascii_lowercase();
    if !CONFIDENCE.contains(&confidence.as_str()) {
        return Err("confidence must be high, medium, low or unknown".into());
    }
    Ok(AgentLine {
        name,
        role,
        patch_label: fields[2].to_owned(),
        source: fields[3].to_owned(),
        confidence,
    })
}

impl Store {
    /// Adds the valid lines in one transaction. A name already in the catalog is rejected, not
    /// overwritten, so an import never changes what a coach has already recorded.
    pub fn import_agents(
        &mut self,
        lines: &[AgentLine],
        bad: Vec<LineProblem>,
    ) -> CoreResult<ImportReport> {
        let mut report = ImportReport {
            added: Vec::new(),
            rejected: bad,
        };
        let tx = self.conn_mut().transaction()?;
        for agent in lines {
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM agent WHERE name = ?1 COLLATE NOCASE)",
                params![agent.name],
                |r| r.get(0),
            )?;
            if exists {
                report.rejected.push(LineProblem {
                    line: 0,
                    reason: format!("{} is already in the catalog", agent.name),
                });
                continue;
            }
            tx.execute(
                "INSERT INTO agent (id, name, role, patch_label, source, confidence)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    new_opaque_id("agt"),
                    agent.name,
                    agent.role,
                    agent.patch_label,
                    agent.source,
                    agent.confidence
                ],
            )?;
            report.added.push(agent.name.clone());
        }
        tx.commit()?;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_good_lines_and_explains_bad_ones() {
        let text = "# comment\n\nSynthetic A | Duelist | 9.10 | patch notes, synthetic | high\nSynthetic B | flyer | 9.10 | x | low\nSynthetic C | sentinel | 9.10 | x\n";
        let (ok, bad) = parse_agent_lines(text).unwrap();
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].role, "duelist");
        assert_eq!(bad.len(), 2);
        assert_eq!(bad[0].line, 4);
        assert!(bad[0].reason.contains("role"));
        assert!(bad[1].reason.contains("five fields"));
    }

    #[test]
    fn rejects_oversized_imports() {
        let text = "x | duelist | p | s | low\n".repeat(MAX_LINES + 1);
        assert!(parse_agent_lines(&text).is_err());
    }
}
