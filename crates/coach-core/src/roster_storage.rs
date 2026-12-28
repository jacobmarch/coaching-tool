//! Storage for players, teams, seasons and memberships. Kept separate from `storage.rs`
//! so each feature's queries stay in one place. Migration 2 creates these tables.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::roster::{Membership, Player, Role, RosterEntry, Season, validate_date, validate_name};
use crate::storage::Store;

impl Store {
    pub fn create_player(&mut self, display_name: &str, now_ms: i64) -> CoreResult<Player> {
        let name = validate_name("displayName", display_name)?;
        let id = new_opaque_id("ply");
        self.conn().execute(
            "INSERT INTO player (id, display_name, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?3)",
            params![id, name, now_ms],
        )?;
        Ok(Player {
            id,
            display_name: name,
        })
    }

    /// Renames a player. Memberships and history reference the ID, so they are unaffected.
    pub fn rename_player(
        &mut self,
        player_id: &str,
        display_name: &str,
        now_ms: i64,
    ) -> CoreResult<Player> {
        let name = validate_name("displayName", display_name)?;
        let changed = self.conn().execute(
            "UPDATE player SET display_name = ?2, updated_at_ms = ?3 WHERE id = ?1",
            params![player_id, name, now_ms],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "player" });
        }
        Ok(Player {
            id: player_id.to_owned(),
            display_name: name,
        })
    }

    /// Saves that a scoreboard name means this roster player. The key is the normalized name, so a
    /// name already mapped to another player is refused rather than moved silently.
    pub fn add_player_alias(
        &mut self,
        alias: &str,
        player_id: &str,
        now_ms: i64,
    ) -> CoreResult<()> {
        let key = crate::scoreboard::name_key(alias);
        if key.is_empty() {
            return Err(CoreError::Validation {
                field: "alias",
                reason: "alias is empty after removing punctuation".into(),
            });
        }
        let exists: bool = self
            .conn()
            .query_row(
                "SELECT 1 FROM player WHERE id = ?1",
                params![player_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            return Err(CoreError::NotFound { entity: "player" });
        }
        let changed = self.conn().execute(
            "INSERT OR IGNORE INTO player_alias (alias_norm, player_id, created_at_ms) VALUES (?1, ?2, ?3)",
            params![key, player_id, now_ms],
        )?;
        if changed == 0 {
            let current: String = self.conn().query_row(
                "SELECT player_id FROM player_alias WHERE alias_norm = ?1",
                params![key],
                |r| r.get(0),
            )?;
            if current != player_id {
                return Err(CoreError::Validation {
                    field: "alias",
                    reason: "this name already belongs to another player".into(),
                });
            }
        }
        Ok(())
    }

    /// Saved aliases as (normalized alias, player id).
    pub fn list_player_aliases(&self) -> CoreResult<Vec<(String, String)>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT alias_norm, player_id FROM player_alias ORDER BY alias_norm")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn list_players(&self) -> CoreResult<Vec<Player>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, display_name FROM player ORDER BY display_name COLLATE NOCASE, id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Player {
                id: r.get(0)?,
                display_name: r.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn create_team(&mut self, name: &str, now_ms: i64) -> CoreResult<String> {
        let name = validate_name("teamName", name)?;
        let id = new_opaque_id("tem");
        self.conn().execute(
            "INSERT INTO team (id, name, created_at_ms) VALUES (?1, ?2, ?3)",
            params![id, name, now_ms],
        )?;
        Ok(id)
    }

    pub fn create_season(
        &mut self,
        team_id: &str,
        name: &str,
        starts_on: &str,
    ) -> CoreResult<Season> {
        let name = validate_name("seasonName", name)?;
        let starts_on = validate_date("startsOn", starts_on)?;
        let id = new_opaque_id("sea");
        self.conn().execute(
            "INSERT INTO season (id, team_id, name, starts_on) VALUES (?1, ?2, ?3, ?4)",
            params![id, team_id, name, starts_on],
        )?;
        Ok(Season {
            id,
            team_id: team_id.to_owned(),
            name,
            starts_on,
            ends_on: None,
        })
    }

    /// Adds a player to a season. A player can hold one membership per season at a time.
    pub fn add_membership(
        &mut self,
        season_id: &str,
        player_id: &str,
        role: Role,
        start_on: &str,
    ) -> CoreResult<Membership> {
        let start_on = validate_date("startOn", start_on)?;
        let id = new_opaque_id("mem");
        let tx = self.conn_mut().transaction()?;
        let open: Option<String> = tx
            .query_row(
                "SELECT id FROM membership WHERE season_id = ?1 AND player_id = ?2 AND end_on IS NULL",
                params![season_id, player_id],
                |r| r.get(0),
            )
            .optional()?;
        if open.is_some() {
            return Err(CoreError::Validation {
                field: "playerId",
                reason: "this player already has an open place in the season".into(),
            });
        }
        tx.execute(
            "INSERT INTO membership (id, season_id, player_id, role, start_on) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, season_id, player_id, role.as_db_str(), start_on],
        )?;
        tx.commit()?;
        Ok(Membership {
            id,
            season_id: season_id.to_owned(),
            player_id: player_id.to_owned(),
            role,
            start_on,
            end_on: None,
        })
    }

    /// Ends a membership on a date, which keeps it in history. End cannot precede start.
    pub fn end_membership(&mut self, membership_id: &str, end_on: &str) -> CoreResult<()> {
        let end_on = validate_date("endOn", end_on)?;
        let tx = self.conn_mut().transaction()?;
        let start: String = tx
            .query_row(
                "SELECT start_on FROM membership WHERE id = ?1",
                params![membership_id],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(CoreError::NotFound {
                entity: "membership",
            })?;
        if end_on < start {
            return Err(CoreError::Validation {
                field: "endOn",
                reason: "cannot be before the start date".into(),
            });
        }
        tx.execute(
            "UPDATE membership SET end_on = ?2 WHERE id = ?1",
            params![membership_id, end_on],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_teams(&self) -> CoreResult<Vec<(String, String)>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT id, name FROM team ORDER BY name COLLATE NOCASE, id")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn list_seasons(&self, team_id: &str) -> CoreResult<Vec<Season>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, team_id, name, starts_on, ends_on FROM season WHERE team_id = ?1 ORDER BY starts_on DESC, id",
        )?;
        let rows = stmt.query_map(params![team_id], |r| {
            Ok(Season {
                id: r.get(0)?,
                team_id: r.get(1)?,
                name: r.get(2)?,
                starts_on: r.get(3)?,
                ends_on: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Current roster for a season: memberships that have no end date.
    pub fn season_roster(&self, season_id: &str) -> CoreResult<Vec<RosterEntry>> {
        self.roster_query(
            "WHERE m.season_id = ?1 AND m.end_on IS NULL ORDER BY m.role, p.display_name COLLATE NOCASE",
            season_id,
        )
    }

    /// Every membership a player has held, across seasons, with the player's current name.
    pub fn player_history(&self, player_id: &str) -> CoreResult<Vec<RosterEntry>> {
        self.roster_query(
            "WHERE m.player_id = ?1 ORDER BY m.start_on, m.id",
            player_id,
        )
    }

    fn roster_query(&self, clause: &str, key: &str) -> CoreResult<Vec<RosterEntry>> {
        let sql = format!(
            "SELECT m.id, m.season_id, m.player_id, m.role, m.start_on, m.end_on, p.display_name
               FROM membership m JOIN player p ON p.id = m.player_id {clause}"
        );
        let mut stmt = self.conn().prepare(&sql)?;
        let rows = stmt.query_map(params![key], |r| {
            let role_raw: String = r.get(3)?;
            let role = Role::from_db_str(&role_raw).ok_or_else(|| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "unknown role",
                    )),
                )
            })?;
            Ok(RosterEntry {
                membership: Membership {
                    id: r.get(0)?,
                    season_id: r.get(1)?,
                    player_id: r.get(2)?,
                    role,
                    start_on: r.get(4)?,
                    end_on: r.get(5)?,
                },
                player_name: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
