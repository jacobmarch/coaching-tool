//! Storage for the agent catalog, compositions, slots, source copies and published versions.

use rusqlite::{OptionalExtension, params};

use crate::composition::{
    AbilityChange, Composition, CompositionKind, SLOTS, Slot, Warning, validate_map,
    validate_slot_no, warnings_for,
};
use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::roster::validate_name;
use crate::storage::Store;

impl Store {
    /// Adds a patch label. Labels are unique, so re-adding a patch returns an error rather than a copy.
    pub fn add_patch(&mut self, label: &str) -> CoreResult<String> {
        let label = validate_name("patch", label)?;
        let id = new_opaque_id("pat");
        self.conn().execute(
            "INSERT INTO patch (id, label) VALUES (?1, ?2)",
            params![id, label],
        )?;
        Ok(id)
    }

    pub fn add_agent(&mut self, name: &str, role: &str) -> CoreResult<String> {
        let name = validate_name("agent", name)?;
        if !["duelist", "initiator", "controller", "sentinel"].contains(&role) {
            return Err(CoreError::Validation {
                field: "role",
                reason: "unknown role".into(),
            });
        }
        let id = new_opaque_id("agt");
        self.conn().execute(
            "INSERT INTO agent (id, name, role) VALUES (?1, ?2, ?3)",
            params![id, name, role],
        )?;
        Ok(id)
    }

    /// One ability per agent, slot and patch. `verified` false marks an estimate or placeholder.
    pub fn add_ability(
        &mut self,
        agent_id: &str,
        patch_id: &str,
        slot: &str,
        name: &str,
        verified: bool,
    ) -> CoreResult<String> {
        let name = validate_name("ability", name)?;
        if !["C", "Q", "E", "X"].contains(&slot) {
            return Err(CoreError::Validation {
                field: "slot",
                reason: "ability slots are C, Q, E or X".into(),
            });
        }
        let id = new_opaque_id("abl");
        self.conn().execute(
            "INSERT INTO ability (id, agent_id, patch_id, slot, name, verified) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, agent_id, patch_id, slot, name, i64::from(verified)],
        )?;
        Ok(id)
    }

    /// Creates a composition with five empty slots at revision 1.
    pub fn create_composition(
        &mut self,
        name: &str,
        map: &str,
        kind: CompositionKind,
        patch_id: &str,
        now_ms: i64,
    ) -> CoreResult<String> {
        let name = validate_name("name", name)?;
        let map = validate_map(map)?;
        let id = new_opaque_id("cmp");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO composition (id, name, map, kind, patch_id, source_id, revision, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, NULL, 1, ?6)",
            params![id, name, map, kind.as_db_str(), patch_id, now_ms],
        )?;
        for n in 1..=SLOTS {
            tx.execute(
                "INSERT INTO composition_slot (composition_id, slot_no) VALUES (?1, ?2)",
                params![id, n],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn get_composition(&self, id: &str) -> CoreResult<Composition> {
        let head = self
            .conn()
            .query_row(
                "SELECT name, map, kind, patch_id, source_id, revision FROM composition WHERE id = ?1",
                params![id],
                |r| {
                    let kind_raw: String = r.get(2)?;
                    let kind = CompositionKind::from_db_str(&kind_raw).ok_or_else(|| {
                        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(std::io::Error::other("bad kind")))
                    })?;
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, kind, r.get::<_, String>(3)?, r.get::<_, Option<String>>(4)?, r.get::<_, i64>(5)?))
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "composition" })?;
        let mut stmt = self.conn().prepare(
            "SELECT slot_no, player_id, agent_id FROM composition_slot WHERE composition_id = ?1 ORDER BY slot_no",
        )?;
        let slots = stmt
            .query_map(params![id], |r| {
                Ok(Slot {
                    slot_no: r.get::<_, u8>(0)?,
                    player_id: r.get(1)?,
                    agent_id: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Composition {
            id: id.to_owned(),
            name: head.0,
            map: head.1,
            kind: head.2,
            patch_id: head.3,
            source_id: head.4,
            revision: head.5,
            slots,
        })
    }

    pub fn list_compositions(
        &self,
        map: &str,
    ) -> CoreResult<Vec<(String, String, CompositionKind)>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, kind FROM composition WHERE map = ?1 ORDER BY kind, name COLLATE NOCASE, id",
        )?;
        let rows = stmt.query_map(params![map], |r| {
            let kind_raw: String = r.get(2)?;
            let kind = CompositionKind::from_db_str(&kind_raw).ok_or_else(|| {
                rusqlite::Error::FromSqlConversionFailure(
                    2,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::other("bad kind")),
                )
            })?;
            Ok((r.get(0)?, r.get(1)?, kind))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Sets one slot. Needs the expected revision. Returns the composition at the new revision.
    pub fn set_slot(
        &mut self,
        comp_id: &str,
        expected_revision: i64,
        slot_no: u8,
        player_id: Option<&str>,
        agent_id: Option<&str>,
        now_ms: i64,
    ) -> CoreResult<Composition> {
        validate_slot_no(slot_no)?;
        let tx = self.conn_mut().transaction()?;
        let actual: i64 = tx
            .query_row(
                "SELECT revision FROM composition WHERE id = ?1",
                params![comp_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(CoreError::NotFound {
                entity: "composition",
            })?;
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        tx.execute(
            "UPDATE composition_slot SET player_id = ?3, agent_id = ?4 WHERE composition_id = ?1 AND slot_no = ?2",
            params![comp_id, slot_no, player_id, agent_id],
        )?;
        tx.execute(
            "UPDATE composition SET revision = revision + 1, updated_at_ms = ?2 WHERE id = ?1",
            params![comp_id, now_ms],
        )?;
        tx.commit()?;
        self.get_composition(comp_id)
    }

    /// Warnings for the current draft. Never blocks a save.
    pub fn composition_warnings(&self, comp_id: &str) -> CoreResult<Vec<Warning>> {
        let comp = self.get_composition(comp_id)?;
        let patch = comp.patch_id.clone();
        let in_patch = |agent: &str| -> bool {
            self.conn()
                .query_row(
                    "SELECT 1 FROM ability WHERE agent_id = ?1 AND patch_id = ?2 LIMIT 1",
                    params![agent, patch],
                    |_| Ok(()),
                )
                .optional()
                .ok()
                .flatten()
                .is_some()
        };
        Ok(warnings_for(&comp.slots, &in_patch))
    }

    /// Publishes an immutable snapshot at the next version. The draft itself stays editable.
    pub fn publish_composition(
        &mut self,
        comp_id: &str,
        expected_revision: i64,
        now_ms: i64,
    ) -> CoreResult<i64> {
        let comp = self.get_composition(comp_id)?;
        if comp.revision != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual: comp.revision,
            });
        }
        let slots_json = serde_json::to_string(&comp.slots).map_err(|_| CoreError::Validation {
            field: "slots",
            reason: "could not encode".into(),
        })?;
        let tx = self.conn_mut().transaction()?;
        let next: i64 = tx.query_row(
            "SELECT COALESCE(MAX(version), 0) + 1 FROM composition_version WHERE composition_id = ?1",
            params![comp_id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO composition_version (composition_id, version, patch_id, slots_json, published_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![comp_id, next, comp.patch_id, slots_json, now_ms],
        )?;
        tx.commit()?;
        Ok(next)
    }

    /// A source copy records its lineage. Edits to the copy never change the source.
    pub fn copy_composition(
        &mut self,
        source_id: &str,
        new_name: &str,
        now_ms: i64,
    ) -> CoreResult<String> {
        let src = self.get_composition(source_id)?;
        let name = validate_name("name", new_name)?;
        let id = new_opaque_id("cmp");
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "INSERT INTO composition (id, name, map, kind, patch_id, source_id, revision, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            params![id, name, src.map, src.kind.as_db_str(), src.patch_id, source_id, now_ms],
        )?;
        for s in &src.slots {
            tx.execute(
                "INSERT INTO composition_slot (composition_id, slot_no, player_id, agent_id) VALUES (?1, ?2, ?3, ?4)",
                params![id, s.slot_no, s.player_id, s.agent_id],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Changes the agent in a slot and reports which abilities drop out and which come in.
    pub fn swap_agent(
        &mut self,
        comp_id: &str,
        expected_revision: i64,
        slot_no: u8,
        new_agent_id: &str,
        now_ms: i64,
    ) -> CoreResult<(Composition, AbilityChange)> {
        let before = self.get_composition(comp_id)?;
        let old_agent = before
            .slots
            .iter()
            .find(|s| s.slot_no == slot_no)
            .and_then(|s| s.agent_id.clone());
        let change = AbilityChange {
            removed: match &old_agent {
                Some(a) => self.ability_names(a, &before.patch_id)?,
                None => Vec::new(),
            },
            added: self.ability_names(new_agent_id, &before.patch_id)?,
        };
        let player = before
            .slots
            .iter()
            .find(|s| s.slot_no == slot_no)
            .and_then(|s| s.player_id.clone());
        let updated = self.set_slot(
            comp_id,
            expected_revision,
            slot_no,
            player.as_deref(),
            Some(new_agent_id),
            now_ms,
        )?;
        Ok((updated, change))
    }

    fn ability_names(&self, agent_id: &str, patch_id: &str) -> CoreResult<Vec<String>> {
        let mut stmt = self.conn().prepare(
            "SELECT slot || ' ' || name FROM ability WHERE agent_id = ?1 AND patch_id = ?2 ORDER BY slot",
        )?;
        let rows = stmt.query_map(params![agent_id, patch_id], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Published versions, oldest first, with their patch and slots.
    pub fn composition_versions(&self, comp_id: &str) -> CoreResult<Vec<(i64, String, String)>> {
        let mut stmt = self.conn().prepare(
            "SELECT version, patch_id, slots_json FROM composition_version WHERE composition_id = ?1 ORDER BY version",
        )?;
        let rows = stmt.query_map(params![comp_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

/// (id, label) for patches, and (id, name, role) for agents.
pub type CatalogRows = (Vec<(String, String)>, Vec<(String, String, String)>);

impl Store {
    /// Loads a small synthetic catalog for development and tests. Only runs on an empty catalog.
    /// Names are placeholders, not game data.
    pub fn seed_synthetic_catalog(&mut self) -> CoreResult<bool> {
        let existing: i64 = self
            .conn()
            .query_row("SELECT COUNT(*) FROM patch", [], |r| r.get(0))?;
        if existing > 0 {
            return Ok(false);
        }
        let patch = self.add_patch("Synthetic patch 1")?;
        let roles = [
            ("Synthetic Duelist A", "duelist"),
            ("Synthetic Initiator B", "initiator"),
            ("Synthetic Controller C", "controller"),
            ("Synthetic Sentinel D", "sentinel"),
            ("Synthetic Duelist E", "duelist"),
        ];
        for (name, role) in roles {
            let agent = self.add_agent(name, role)?;
            self.add_ability(&agent, &patch, "C", "Placeholder C", false)?;
            self.add_ability(&agent, &patch, "X", "Placeholder X", false)?;
        }
        Ok(true)
    }

    pub fn catalog(&self) -> CoreResult<CatalogRows> {
        let mut p = self
            .conn()
            .prepare("SELECT id, label FROM patch ORDER BY label")?;
        let patches = p
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        let mut a = self
            .conn()
            .prepare("SELECT id, name, role FROM agent ORDER BY name COLLATE NOCASE")?;
        let agents = a
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok((patches, agents))
    }
}
