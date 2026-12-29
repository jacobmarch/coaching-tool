//! Storage for players, teams, seasons and memberships. Kept separate from `storage.rs`
//! so each feature's queries stay in one place. Migration 2 creates these tables.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::new_opaque_id;
use crate::roster::{
    Membership, Player, PlayerImpact, Role, RosterEntry, Season, SeasonImpact, TeamImpact,
    validate_date, validate_name,
};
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

// Edit and delete for saved roster records. Each delete reports its impact first (`*_impact`),
// and refuses when it would remove coaching or match data.
impl Store {
    fn count(&self, sql: &str, key: &str) -> CoreResult<i64> {
        Ok(self.conn().query_row(sql, params![key], |r| r.get(0))?)
    }

    fn require_row(&self, table: &'static str, id: &str) -> CoreResult<()> {
        let found: bool = self
            .conn()
            .query_row(
                &format!("SELECT 1 FROM {table} WHERE id = ?1"),
                params![id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if found {
            Ok(())
        } else {
            Err(CoreError::NotFound { entity: table })
        }
    }

    pub fn player_impact(&self, player_id: &str) -> CoreResult<PlayerImpact> {
        self.require_row("player", player_id)?;
        let by = |sql: &str| self.count(sql, player_id);
        let places = by("SELECT COUNT(*) FROM membership WHERE player_id = ?1")?;
        let aliases = by("SELECT COUNT(*) FROM player_alias WHERE player_id = ?1")?;
        let observations = by("SELECT COUNT(*) FROM observation_player WHERE player_id = ?1")?;
        let assessments = by("SELECT COUNT(*) FROM player_assessment WHERE player_id = ?1")?;
        let objectives = by("SELECT COUNT(*) FROM objective WHERE player_id = ?1")?;
        let compositions = by("SELECT COUNT(*) FROM composition_slot WHERE player_id = ?1")?;
        let practice = by("SELECT COUNT(*) FROM practice_activity_player WHERE player_id = ?1")?
            + by("SELECT COUNT(*) FROM practice_attendance WHERE player_id = ?1")?;
        let scoreboard_rows = by("SELECT COUNT(*) FROM player_map_stat WHERE player_id = ?1")?;
        let linked_records =
            observations + assessments + objectives + compositions + practice + scoreboard_rows;
        Ok(PlayerImpact {
            places,
            aliases,
            linked_records,
            observations,
            assessments,
            objectives,
            compositions,
            practice,
            scoreboard_rows,
        })
    }

    /// Deletes a player who has no coaching or match records. Their roster places and saved
    /// scoreboard names go with them; the caller shows those counts first.
    pub fn delete_player(&mut self, player_id: &str) -> CoreResult<()> {
        let impact = self.player_impact(player_id)?;
        if impact.linked_records > 0 {
            let used: Vec<String> = [
                (impact.observations, "observations"),
                (impact.assessments, "player assessments"),
                (impact.objectives, "development objectives"),
                (impact.compositions, "composition slots"),
                (impact.practice, "practice entries"),
                (impact.scoreboard_rows, "scoreboard rows"),
            ]
            .iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, what)| format!("{n} {what}"))
            .collect();
            return Err(CoreError::Validation {
                field: "playerId",
                reason: format!(
                    "This player is used by {}. Remove or change those records first, then delete the player.",
                    used.join(", ")
                ),
            });
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM membership WHERE player_id = ?1",
            params![player_id],
        )?;
        tx.execute(
            "DELETE FROM player_alias WHERE player_id = ?1",
            params![player_id],
        )?;
        tx.execute("DELETE FROM player WHERE id = ?1", params![player_id])?;
        tx.commit()?;
        Ok(())
    }

    /// Changes a roster place: role, start date and end date (None keeps the place open).
    pub fn update_membership(
        &mut self,
        membership_id: &str,
        role: Role,
        start_on: &str,
        end_on: Option<&str>,
    ) -> CoreResult<()> {
        let start_on = validate_date("startOn", start_on)?;
        let end_on = end_on.map(|d| validate_date("endOn", d)).transpose()?;
        if end_on.as_ref().is_some_and(|end| *end < start_on) {
            return Err(CoreError::Validation {
                field: "endOn",
                reason: "cannot be before the start date".into(),
            });
        }
        let tx = self.conn_mut().transaction()?;
        let (season_id, player_id): (String, String) = tx
            .query_row(
                "SELECT season_id, player_id FROM membership WHERE id = ?1",
                params![membership_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(CoreError::NotFound {
                entity: "membership",
            })?;
        if end_on.is_none() {
            let other_open: Option<String> = tx
                .query_row(
                    "SELECT id FROM membership WHERE season_id = ?1 AND player_id = ?2 AND end_on IS NULL AND id <> ?3",
                    params![season_id, player_id, membership_id],
                    |r| r.get(0),
                )
                .optional()?;
            if other_open.is_some() {
                return Err(CoreError::Validation {
                    field: "endOn",
                    reason: "this player already has an open place in the season".into(),
                });
            }
        }
        tx.execute(
            "UPDATE membership SET role = ?2, start_on = ?3, end_on = ?4 WHERE id = ?1",
            params![membership_id, role.as_db_str(), start_on, end_on],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Removes a roster place entered by mistake. Use `end_membership` to keep it in history.
    pub fn delete_membership(&mut self, membership_id: &str) -> CoreResult<()> {
        let changed = self.conn().execute(
            "DELETE FROM membership WHERE id = ?1",
            params![membership_id],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound {
                entity: "membership",
            });
        }
        Ok(())
    }

    pub fn rename_team(&mut self, team_id: &str, name: &str) -> CoreResult<()> {
        let name = validate_name("teamName", name)?;
        let changed = self.conn().execute(
            "UPDATE team SET name = ?2 WHERE id = ?1",
            params![team_id, name],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "team" });
        }
        Ok(())
    }

    pub fn update_season(
        &mut self,
        season_id: &str,
        name: &str,
        starts_on: &str,
    ) -> CoreResult<()> {
        let name = validate_name("seasonName", name)?;
        let starts_on = validate_date("startsOn", starts_on)?;
        let changed = self.conn().execute(
            "UPDATE season SET name = ?2, starts_on = ?3 WHERE id = ?1",
            params![season_id, name, starts_on],
        )?;
        if changed == 0 {
            return Err(CoreError::NotFound { entity: "season" });
        }
        Ok(())
    }

    pub fn season_impact(&self, season_id: &str) -> CoreResult<SeasonImpact> {
        self.require_row("season", season_id)?;
        let places = self.count(
            "SELECT COUNT(*) FROM membership WHERE season_id = ?1",
            season_id,
        )?;
        Ok(SeasonImpact { places })
    }

    /// Deletes a season and its roster places. Players stay in the library.
    pub fn delete_season(&mut self, season_id: &str) -> CoreResult<()> {
        self.require_row("season", season_id)?;
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM membership WHERE season_id = ?1",
            params![season_id],
        )?;
        tx.execute("DELETE FROM season WHERE id = ?1", params![season_id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn team_impact(&self, team_id: &str) -> CoreResult<TeamImpact> {
        self.require_row("team", team_id)?;
        Ok(TeamImpact {
            seasons: self.count("SELECT COUNT(*) FROM season WHERE team_id = ?1", team_id)?,
            places: self.count(
                "SELECT COUNT(*) FROM membership WHERE season_id IN (SELECT id FROM season WHERE team_id = ?1)",
                team_id,
            )?,
            sessions: self.count("SELECT COUNT(*) FROM match_session WHERE team_id = ?1", team_id)?,
            practice_plans: self.count("SELECT COUNT(*) FROM practice_plan WHERE team_id = ?1", team_id)?,
        })
    }

    /// Deletes a team with its seasons and roster places. Refused while match sessions or
    /// practice plans are tagged with the team, since those would lose their link.
    pub fn delete_team(&mut self, team_id: &str) -> CoreResult<()> {
        let impact = self.team_impact(team_id)?;
        if impact.sessions > 0 || impact.practice_plans > 0 {
            return Err(CoreError::Validation {
                field: "teamId",
                reason: format!(
                    "{} match sessions and {} practice plans belong to this team. Keep the team, or move those first.",
                    impact.sessions, impact.practice_plans
                ),
            });
        }
        let tx = self.conn_mut().transaction()?;
        tx.execute(
            "DELETE FROM membership WHERE season_id IN (SELECT id FROM season WHERE team_id = ?1)",
            params![team_id],
        )?;
        tx.execute("DELETE FROM season WHERE team_id = ?1", params![team_id])?;
        tx.execute("DELETE FROM team WHERE id = ?1", params![team_id])?;
        tx.commit()?;
        Ok(())
    }
}
