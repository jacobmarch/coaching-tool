//! SQLite persistence. One `Store` owns one connection. The Tauri shell moves the `Store`
//! onto a dedicated worker thread, so SQLite never runs on the UI or async executor.

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;
use crate::strategy::{Side, Strategy, StrategyDraft, StrategySummary};

/// A forward-only schema step. Released migrations are never edited; add a new one instead.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub sql: &'static str,
}

pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: r#"
        CREATE TABLE strategy (
            id            TEXT PRIMARY KEY NOT NULL,
            name          TEXT NOT NULL CHECK (length(name) > 0),
            map           TEXT NOT NULL,
            side          TEXT NOT NULL CHECK (side IN ('attack', 'defense')),
            objective     TEXT NOT NULL,
            note_markdown TEXT NOT NULL,
            revision      INTEGER NOT NULL CHECK (revision >= 1),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX strategy_list_idx ON strategy (updated_at_ms DESC, id);
    "#,
    },
    Migration {
        version: 2,
        sql: r#"
        CREATE TABLE player (
            id            TEXT PRIMARY KEY NOT NULL,
            display_name  TEXT NOT NULL CHECK (length(display_name) > 0),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE team (
            id            TEXT PRIMARY KEY NOT NULL,
            name          TEXT NOT NULL CHECK (length(name) > 0),
            created_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE season (
            id         TEXT PRIMARY KEY NOT NULL,
            team_id    TEXT NOT NULL REFERENCES team (id) ON DELETE RESTRICT,
            name       TEXT NOT NULL CHECK (length(name) > 0),
            starts_on  TEXT NOT NULL,
            ends_on    TEXT
        ) STRICT;
        CREATE INDEX season_team_idx ON season (team_id, starts_on);
        CREATE TABLE membership (
            id         TEXT PRIMARY KEY NOT NULL,
            season_id  TEXT NOT NULL REFERENCES season (id) ON DELETE RESTRICT,
            player_id  TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            role       TEXT NOT NULL CHECK (role IN ('starter', 'substitute', 'benched')),
            start_on   TEXT NOT NULL,
            end_on     TEXT,
            CHECK (end_on IS NULL OR end_on >= start_on)
        ) STRICT;
        CREATE INDEX membership_season_idx ON membership (season_id, end_on);
        CREATE INDEX membership_player_idx ON membership (player_id, start_on);
        -- At most one open place per player in a season. Closed rows are history and may repeat.
        CREATE UNIQUE INDEX membership_one_open_idx
            ON membership (season_id, player_id) WHERE end_on IS NULL;
    "#,
    },
    Migration {
        version: 3,
        sql: r#"
        CREATE TABLE tactical_document (
            strategy_id    TEXT PRIMARY KEY NOT NULL REFERENCES strategy (id) ON DELETE RESTRICT,
            schema_version INTEGER NOT NULL CHECK (schema_version >= 1),
            document_json  TEXT NOT NULL CHECK (length(document_json) <= 2000000),
            revision       INTEGER NOT NULL CHECK (revision >= 1),
            updated_at_ms  INTEGER NOT NULL
        ) STRICT;
    "#,
    },
    Migration {
        version: 4,
        sql: r#"
        CREATE TABLE patch (
            id    TEXT PRIMARY KEY NOT NULL,
            label TEXT NOT NULL UNIQUE CHECK (length(label) > 0)
        ) STRICT;
        CREATE TABLE agent (
            id   TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL UNIQUE CHECK (length(name) > 0),
            role TEXT NOT NULL CHECK (role IN ('duelist', 'initiator', 'controller', 'sentinel'))
        ) STRICT;
        CREATE TABLE ability (
            id       TEXT PRIMARY KEY NOT NULL,
            agent_id TEXT NOT NULL REFERENCES agent (id) ON DELETE RESTRICT,
            patch_id TEXT NOT NULL REFERENCES patch (id) ON DELETE RESTRICT,
            slot     TEXT NOT NULL CHECK (slot IN ('C', 'Q', 'E', 'X')),
            name     TEXT NOT NULL CHECK (length(name) > 0),
            verified INTEGER NOT NULL CHECK (verified IN (0, 1)),
            UNIQUE (agent_id, patch_id, slot)
        ) STRICT;
        CREATE TABLE composition (
            id            TEXT PRIMARY KEY NOT NULL,
            name          TEXT NOT NULL CHECK (length(name) > 0),
            map           TEXT NOT NULL,
            kind          TEXT NOT NULL CHECK (kind IN ('primary', 'alternate')),
            patch_id      TEXT NOT NULL REFERENCES patch (id) ON DELETE RESTRICT,
            source_id     TEXT REFERENCES composition (id) ON DELETE RESTRICT,
            revision      INTEGER NOT NULL CHECK (revision >= 1),
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX composition_map_idx ON composition (map, kind);
        CREATE TABLE composition_slot (
            composition_id TEXT NOT NULL REFERENCES composition (id) ON DELETE CASCADE,
            slot_no        INTEGER NOT NULL CHECK (slot_no BETWEEN 1 AND 5),
            player_id      TEXT REFERENCES player (id) ON DELETE RESTRICT,
            agent_id       TEXT REFERENCES agent (id) ON DELETE RESTRICT,
            PRIMARY KEY (composition_id, slot_no)
        ) STRICT;
        -- Published versions are immutable snapshots. Rows here are never updated.
        CREATE TABLE composition_version (
            composition_id  TEXT NOT NULL REFERENCES composition (id) ON DELETE CASCADE,
            version         INTEGER NOT NULL CHECK (version >= 1),
            patch_id        TEXT NOT NULL REFERENCES patch (id) ON DELETE RESTRICT,
            slots_json      TEXT NOT NULL,
            published_at_ms INTEGER NOT NULL,
            PRIMARY KEY (composition_id, version)
        ) STRICT;
    "#,
    },
    Migration {
        version: 5,
        sql: r#"
        CREATE TABLE match_session (
            id            TEXT PRIMARY KEY NOT NULL,
            name          TEXT NOT NULL CHECK (length(name) > 0),
            opponent      TEXT NOT NULL,
            kind          TEXT NOT NULL CHECK (kind IN ('official', 'scrim', 'ranked', 'other')),
            played_on     TEXT NOT NULL,
            team_id       TEXT REFERENCES team (id) ON DELETE RESTRICT,
            created_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX match_session_date_idx ON match_session (played_on DESC, id);
        CREATE TABLE match_map (
            id          TEXT PRIMARY KEY NOT NULL,
            session_id  TEXT NOT NULL REFERENCES match_session (id) ON DELETE CASCADE,
            map_no      INTEGER NOT NULL CHECK (map_no >= 1),
            map_name    TEXT NOT NULL,
            overtime    INTEGER NOT NULL DEFAULT 0 CHECK (overtime IN (0, 1)),
            UNIQUE (session_id, map_no)
        ) STRICT;
        -- Current outcome of each round. NULL outcome is not stored: unknown rounds have no row.
        CREATE TABLE match_round (
            map_id        TEXT NOT NULL REFERENCES match_map (id) ON DELETE CASCADE,
            round_no      INTEGER NOT NULL CHECK (round_no >= 1),
            outcome       TEXT NOT NULL CHECK (outcome IN ('win', 'loss')),
            revision      INTEGER NOT NULL CHECK (revision >= 1),
            updated_at_ms INTEGER NOT NULL,
            PRIMARY KEY (map_id, round_no)
        ) STRICT;
        -- Append-only log. Undo marks the newest live entry as undone; nothing is deleted.
        -- op_id makes a retried or double-pressed submission a no-op.
        CREATE TABLE match_round_log (
            seq          INTEGER PRIMARY KEY AUTOINCREMENT,
            op_id        TEXT NOT NULL UNIQUE,
            map_id       TEXT NOT NULL REFERENCES match_map (id) ON DELETE CASCADE,
            round_no     INTEGER NOT NULL,
            prev_outcome TEXT CHECK (prev_outcome IN ('win', 'loss')),
            new_outcome  TEXT CHECK (new_outcome IN ('win', 'loss')),
            undone       INTEGER NOT NULL DEFAULT 0 CHECK (undone IN (0, 1)),
            at_ms        INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX match_round_log_map_idx ON match_round_log (map_id, undone, seq);
    "#,
    },
    Migration {
        version: 6,
        sql: r#"
        ALTER TABLE agent ADD COLUMN patch_label TEXT NOT NULL DEFAULT '';
        ALTER TABLE agent ADD COLUMN source TEXT NOT NULL DEFAULT '';
        ALTER TABLE agent ADD COLUMN confidence TEXT NOT NULL DEFAULT 'unknown'
            CHECK (confidence IN ('high', 'medium', 'low', 'unknown'));
        UPDATE agent SET source = 'synthetic placeholder' WHERE source = '';
        "#,
    },
    Migration {
        version: 7,
        sql: r#"
        CREATE TABLE agent_patch (
            agent_id   TEXT NOT NULL REFERENCES agent (id) ON DELETE RESTRICT,
            patch_id   TEXT NOT NULL REFERENCES patch (id) ON DELETE RESTRICT,
            source     TEXT NOT NULL CHECK (length(source) > 0),
            confidence TEXT NOT NULL CHECK (confidence IN ('high', 'medium', 'low', 'unknown')),
            PRIMARY KEY (agent_id, patch_id)
        ) STRICT;
        -- Carry the single-patch fields from migration 6 into one record per agent and patch.
        INSERT OR IGNORE INTO patch (id, label)
            SELECT 'pat_m7_' || lower(hex(randomblob(6))), patch_label
            FROM agent WHERE patch_label <> '' AND patch_label NOT IN (SELECT label FROM patch);
        INSERT INTO agent_patch (agent_id, patch_id, source, confidence)
            SELECT a.id, p.id, a.source, a.confidence
            FROM agent a JOIN patch p ON p.label = a.patch_label
            WHERE a.patch_label <> '' AND a.source <> '';
        -- Ability detail. Unknown stays unknown until a source is recorded.
        ALTER TABLE ability ADD COLUMN range_text TEXT NOT NULL DEFAULT 'unknown' CHECK (length(range_text) > 0);
        ALTER TABLE ability ADD COLUMN radius_text TEXT NOT NULL DEFAULT 'unknown' CHECK (length(radius_text) > 0);
        ALTER TABLE ability ADD COLUMN duration_text TEXT NOT NULL DEFAULT 'unknown' CHECK (length(duration_text) > 0);
        "#,
    },
    Migration {
        version: 8,
        sql: r#"
        CREATE TABLE strategy_version (
            id              TEXT PRIMARY KEY NOT NULL,
            strategy_id     TEXT NOT NULL REFERENCES strategy (id) ON DELETE RESTRICT,
            version_no      INTEGER NOT NULL CHECK (version_no >= 1),
            label           TEXT NOT NULL CHECK (length(label) <= 120),
            snapshot_json   TEXT NOT NULL CHECK (length(snapshot_json) <= 3000000),
            published_at_ms INTEGER NOT NULL,
            UNIQUE (strategy_id, version_no)
        ) STRICT;
        -- Published versions never change. Only the database itself can remove one, and
        -- nothing in the app does.
        CREATE TRIGGER strategy_version_no_update BEFORE UPDATE ON strategy_version
        BEGIN SELECT RAISE(ABORT, 'published versions are immutable'); END;
        CREATE TRIGGER strategy_version_no_delete BEFORE DELETE ON strategy_version
        BEGIN SELECT RAISE(ABORT, 'published versions are immutable'); END;
        "#,
    },
    Migration {
        version: 9,
        sql: r#"
        ALTER TABLE strategy ADD COLUMN composition_id TEXT REFERENCES composition (id) ON DELETE RESTRICT;
        "#,
    },
    Migration {
        version: 10,
        sql: r#"
        -- A strategy attempt is one call made during a round. Attempts keep their own kind, so a
        -- round's primary call drives the default round win rate while the others stay available.
        CREATE TABLE strategy_attempt (
            id                 TEXT PRIMARY KEY NOT NULL,
            strategy_id        TEXT NOT NULL REFERENCES strategy (id) ON DELETE RESTRICT,
            version_id         TEXT REFERENCES strategy_version (id) ON DELETE RESTRICT,
            free_label         TEXT CHECK (free_label IS NULL OR length(free_label) <= 120),
            map_id             TEXT,
            round_no           INTEGER,
            call_order         INTEGER NOT NULL CHECK (call_order >= 1),
            kind               TEXT NOT NULL CHECK (kind IN ('primary', 'secondary', 'aborted', 'repeat')),
            stage_reached      TEXT CHECK (stage_reached IS NULL OR length(stage_reached) <= 64),
            execution_outcome  TEXT CHECK (execution_outcome IS NULL OR execution_outcome IN ('executed', 'partial', 'failed', 'unknown')),
            objective_achieved INTEGER CHECK (objective_achieved IS NULL OR objective_achieved IN (0, 1)),
            site_taken         INTEGER CHECK (site_taken IS NULL OR site_taken IN (0, 1)),
            created_at_ms      INTEGER NOT NULL,
            FOREIGN KEY (map_id, round_no) REFERENCES match_round (map_id, round_no) ON DELETE CASCADE,
            CHECK ((map_id IS NULL) = (round_no IS NULL))
        ) STRICT;
        -- At most one primary attempt per round.
        CREATE UNIQUE INDEX strategy_attempt_one_primary_idx
            ON strategy_attempt (map_id, round_no) WHERE kind = 'primary';
        CREATE INDEX strategy_attempt_version_idx ON strategy_attempt (strategy_id, version_id);
        "#,
    },
    Migration {
        version: 11,
        sql: r#"
        -- Optional round detail. NULL means not recorded, never a guessed value.
        ALTER TABLE match_round ADD COLUMN side TEXT CHECK (side IS NULL OR side IN ('attack', 'defense'));
        ALTER TABLE match_round ADD COLUMN reason TEXT CHECK (
            reason IS NULL OR reason IN ('elimination', 'spike_detonated', 'spike_defused', 'time', 'other', 'unknown'));
        "#,
    },
    Migration {
        version: 12,
        sql: r#"
        -- Overtime is corrected under a revision check and every change is kept in the log.
        ALTER TABLE match_map ADD COLUMN overtime_revision INTEGER NOT NULL DEFAULT 1;
        CREATE TABLE match_overtime_log (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            map_id TEXT NOT NULL REFERENCES match_map(id),
            overtime INTEGER NOT NULL CHECK (overtime IN (0, 1)),
            prior_overtime INTEGER NOT NULL CHECK (prior_overtime IN (0, 1)),
            changed_at_ms INTEGER NOT NULL
        );
        "#,
    },
    Migration {
        version: 13,
        sql: r#"
        -- A name as it appears in a scoreboard, mapped to one roster player. The key is the normalized
        -- name, so one name cannot point at two players.
        CREATE TABLE player_alias (
            alias_norm TEXT PRIMARY KEY NOT NULL,
            player_id TEXT NOT NULL REFERENCES player(id),
            created_at_ms INTEGER NOT NULL
        );
        "#,
    },
    Migration {
        version: 14,
        sql: r#"
        -- One committed scoreboard paste for one map. A live batch is unique by content, so an
        -- identical reimport is refused as already imported. Undo sets undone_at_ms.
        CREATE TABLE scoreboard_batch (
            id TEXT PRIMARY KEY NOT NULL,
            map_id TEXT NOT NULL REFERENCES match_map(id),
            source TEXT NOT NULL,
            content_hash TEXT NOT NULL,
            imported_at_ms INTEGER NOT NULL,
            undone_at_ms INTEGER
        );
        CREATE UNIQUE INDEX scoreboard_batch_live_idx
            ON scoreboard_batch(map_id, content_hash) WHERE undone_at_ms IS NULL;

        -- Per player and map totals. NULL is unavailable, never zero. `manual` is set by a coach's
        -- own correction, which a later import may not replace without being shown the conflict.
        CREATE TABLE player_map_stat (
            map_id TEXT NOT NULL REFERENCES match_map(id),
            player_id TEXT NOT NULL REFERENCES player(id),
            kills INTEGER, deaths INTEGER, assists INTEGER,
            rounds_played INTEGER, damage INTEGER, combat_score INTEGER,
            kast_rounds INTEGER, first_kills INTEGER, first_deaths INTEGER,
            kast_fraction REAL,
            source TEXT NOT NULL,
            batch_id TEXT REFERENCES scoreboard_batch(id),
            manual INTEGER NOT NULL DEFAULT 0 CHECK (manual IN (0, 1)),
            revision INTEGER NOT NULL DEFAULT 1,
            updated_at_ms INTEGER NOT NULL,
            PRIMARY KEY (map_id, player_id)
        );
        "#,
    },
    Migration {
        version: 15,
        sql: r#"
        -- The row as it was before each batch wrote it, so undoing a batch restores exactly that.
        -- written_revision is the revision the batch left behind; a later edit changes it and the
        -- undo leaves that row alone.
        CREATE TABLE scoreboard_change (
            batch_id TEXT NOT NULL REFERENCES scoreboard_batch(id),
            map_id TEXT NOT NULL,
            player_id TEXT NOT NULL,
            was_new INTEGER NOT NULL CHECK (was_new IN (0, 1)),
            prior_kills INTEGER, prior_deaths INTEGER, prior_assists INTEGER,
            prior_rounds_played INTEGER, prior_damage INTEGER, prior_combat_score INTEGER,
            prior_kast_rounds INTEGER, prior_first_kills INTEGER, prior_first_deaths INTEGER,
            prior_kast_fraction REAL,
            prior_source TEXT,
            prior_batch_id TEXT,
            prior_manual INTEGER,
            prior_revision INTEGER,
            written_revision INTEGER NOT NULL,
            PRIMARY KEY (batch_id, player_id)
        );
        "#,
    },
    Migration {
        version: 16,
        sql: r#"
        -- Whether the coach has marked the map finished. Equal scores only mean a draw when complete.
        ALTER TABLE match_map ADD COLUMN completed INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1));
        "#,
    },
    Migration {
        version: 17,
        sql: r#"
        -- Optional round detail. NULL or empty means not recorded, never a guessed value.
        ALTER TABLE match_round ADD COLUMN economy_ours TEXT CHECK (economy_ours IS NULL OR economy_ours IN ('eco', 'semi_eco', 'semi_buy', 'full_buy', 'unknown'));
        ALTER TABLE match_round ADD COLUMN economy_theirs TEXT CHECK (economy_theirs IS NULL OR economy_theirs IN ('eco', 'semi_eco', 'semi_buy', 'full_buy', 'unknown'));
        ALTER TABLE match_round ADD COLUMN plant TEXT CHECK (plant IS NULL OR plant IN ('planted', 'not_planted', 'unknown'));
        ALTER TABLE match_round ADD COLUMN defuse TEXT CHECK (defuse IS NULL OR defuse IN ('defused', 'not_defused', 'unknown'));
        ALTER TABLE match_round ADD COLUMN mistake_tags TEXT NOT NULL DEFAULT '';
        ALTER TABLE match_round ADD COLUMN note TEXT;
        "#,
    },
    Migration {
        version: 18,
        sql: r#"
        -- Notes and ideas. A note keeps its Markdown as plain text; it is shown as text, never as HTML.
        -- Promoting an idea creates a strategy and keeps this note as its source.
        CREATE TABLE note (
            id TEXT PRIMARY KEY NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('note', 'idea')),
            title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            body TEXT NOT NULL DEFAULT '' CHECK (length(body) <= 20000),
            revision INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            promoted_strategy_id TEXT REFERENCES strategy(id),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );
        CREATE TABLE note_tag (
            note_id TEXT NOT NULL REFERENCES note(id) ON DELETE CASCADE,
            tag TEXT NOT NULL CHECK (length(tag) BETWEEN 1 AND 32),
            PRIMARY KEY (note_id, tag)
        );
        CREATE INDEX note_tag_tag_idx ON note_tag(tag);
        CREATE TABLE note_link (
            note_id TEXT NOT NULL REFERENCES note(id) ON DELETE CASCADE,
            target_kind TEXT NOT NULL CHECK (target_kind IN ('strategy', 'player', 'match_map')),
            target_id TEXT NOT NULL,
            PRIMARY KEY (note_id, target_kind, target_id)
        );
        "#,
    },
    Migration {
        version: 19,
        sql: r#"
        -- More optional round detail. Each is unrecorded until the coach sets it.
        ALTER TABLE match_round ADD COLUMN opening_duel TEXT CHECK (opening_duel IS NULL OR opening_duel IN ('ours', 'theirs', 'none', 'unknown'));
        ALTER TABLE match_round ADD COLUMN communication TEXT CHECK (communication IS NULL OR communication IN ('good', 'mixed', 'poor', 'unknown'));
        ALTER TABLE match_round ADD COLUMN execution TEXT CHECK (execution IS NULL OR execution IN ('clean', 'mistake', 'unknown'));
        ALTER TABLE match_round ADD COLUMN hero_ours TEXT CHECK (hero_ours IS NULL OR hero_ours IN ('yes', 'no', 'unknown'));
        ALTER TABLE match_round ADD COLUMN hero_theirs TEXT CHECK (hero_theirs IS NULL OR hero_theirs IN ('yes', 'no', 'unknown'));
        "#,
    },
    Migration {
        version: 20,
        sql: r#"
        -- Archiving hides a note from lists but keeps its links, so restoring it brings them back.
        ALTER TABLE note ADD COLUMN archived_at_ms INTEGER;
        "#,
    },
    Migration {
        version: 21,
        sql: r#"
        -- Film Room. A video is one YouTube source, stored by its 11-character ID only.
        CREATE TABLE film_video (
            id            TEXT PRIMARY KEY NOT NULL,
            youtube_id    TEXT NOT NULL UNIQUE CHECK (length(youtube_id) = 11),
            title         TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            revision      INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        -- Which map a video covers, from a start offset. Several rows may point at one match map.
        CREATE TABLE film_map (
            id            TEXT PRIMARY KEY NOT NULL,
            video_id      TEXT NOT NULL REFERENCES film_video (id) ON DELETE CASCADE,
            map_name      TEXT NOT NULL CHECK (length(map_name) BETWEEN 1 AND 64),
            match_map_id  TEXT REFERENCES match_map (id) ON DELETE SET NULL,
            start_ms      INTEGER NOT NULL CHECK (start_ms BETWEEN 0 AND 36000000)
        ) STRICT;
        CREATE INDEX film_map_video_idx ON film_map (video_id, start_ms);
        CREATE INDEX film_map_match_idx ON film_map (match_map_id);
        -- A timestamp in one video, in milliseconds from its start.
        CREATE TABLE film_marker (
            id            TEXT PRIMARY KEY NOT NULL,
            video_id      TEXT NOT NULL REFERENCES film_video (id) ON DELETE CASCADE,
            at_ms         INTEGER NOT NULL CHECK (at_ms BETWEEN 0 AND 36000000),
            note          TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 2000),
            tags          TEXT NOT NULL DEFAULT '',
            strategy_id   TEXT REFERENCES strategy (id) ON DELETE SET NULL,
            player_id     TEXT REFERENCES player (id) ON DELETE SET NULL,
            revision      INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX film_marker_video_idx ON film_marker (video_id, at_ms);
        CREATE INDEX film_marker_player_idx ON film_marker (player_id);
        "#,
    },
    Migration {
        version: 22,
        sql: r#"
        -- Observations. Design and execution quality are rated separately and never inferred from
        -- the round result. Hero flags are per team and may stay unknown.
        CREATE TABLE observation (
            id              TEXT PRIMARY KEY NOT NULL,
            title           TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            category        TEXT NOT NULL CHECK (category IN ('strategy_design', 'execution', 'communication', 'utility', 'spacing_trades', 'individual_mistake', 'opponent_adaptation', 'exceptional_play')),
            detail          TEXT NOT NULL DEFAULT '' CHECK (length(detail) <= 2000),
            execution_stage TEXT CHECK (execution_stage IS NULL OR length(execution_stage) <= 64),
            follow_up       TEXT NOT NULL DEFAULT '' CHECK (length(follow_up) <= 2000),
            hero_ours       TEXT CHECK (hero_ours IS NULL OR hero_ours IN ('yes', 'no', 'unknown')),
            hero_theirs     TEXT CHECK (hero_theirs IS NULL OR hero_theirs IN ('yes', 'no', 'unknown')),
            revision        INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            created_at_ms   INTEGER NOT NULL,
            updated_at_ms   INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE observation_player (
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE CASCADE,
            player_id      TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            PRIMARY KEY (observation_id, player_id)
        ) STRICT;
        CREATE INDEX observation_player_player_idx ON observation_player (player_id);
        CREATE TABLE observation_tag (
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE CASCADE,
            tag            TEXT NOT NULL CHECK (length(tag) BETWEEN 1 AND 32),
            PRIMARY KEY (observation_id, tag)
        ) STRICT;
        CREATE INDEX observation_tag_tag_idx ON observation_tag (tag);
        -- Evidence links. Deleting an attempt or a clip removes only the link, never the observation.
        CREATE TABLE observation_attempt (
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE CASCADE,
            attempt_id     TEXT NOT NULL REFERENCES strategy_attempt (id) ON DELETE CASCADE,
            PRIMARY KEY (observation_id, attempt_id)
        ) STRICT;
        CREATE INDEX observation_attempt_attempt_idx ON observation_attempt (attempt_id);
        CREATE TABLE observation_marker (
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE CASCADE,
            marker_id      TEXT NOT NULL REFERENCES film_marker (id) ON DELETE CASCADE,
            PRIMARY KEY (observation_id, marker_id)
        ) STRICT;
        CREATE INDEX observation_marker_marker_idx ON observation_marker (marker_id);
        CREATE TABLE observation_quality (
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE CASCADE,
            axis           TEXT NOT NULL CHECK (axis IN ('design', 'execution')),
            rating         TEXT NOT NULL CHECK (rating IN ('good', 'mixed', 'poor', 'unknown')),
            rationale      TEXT NOT NULL DEFAULT '' CHECK (length(rationale) <= 2000),
            PRIMARY KEY (observation_id, axis)
        ) STRICT;
        "#,
    },
    Migration {
        version: 23,
        sql: r#"
        -- Source-reported rates kept beside the raw totals. A raw total always wins when both exist.
        ALTER TABLE player_map_stat ADD COLUMN reported_adr REAL CHECK (reported_adr IS NULL OR reported_adr >= 0);
        ALTER TABLE player_map_stat ADD COLUMN reported_acs REAL CHECK (reported_acs IS NULL OR reported_acs >= 0);
        -- Set when a coach changes an observation's evidence. Reconciling clears it.
        ALTER TABLE observation ADD COLUMN needs_review INTEGER NOT NULL DEFAULT 0 CHECK (needs_review IN (0, 1));
        ALTER TABLE observation ADD COLUMN reconciled_at_ms INTEGER;
        "#,
    },
    Migration {
        version: 24,
        sql: r#"
        -- Dated assessments on a rubric version. Every criterion of the role is rated once, 1 to 4.
        CREATE TABLE player_assessment (
            id             TEXT PRIMARY KEY NOT NULL,
            player_id      TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            rubric_version TEXT NOT NULL,
            role           TEXT NOT NULL CHECK (role IN ('duelist', 'controller', 'initiator', 'sentinel', 'flex')),
            rationale      TEXT NOT NULL DEFAULT '' CHECK (length(rationale) <= 2000),
            review_on      TEXT NOT NULL CHECK (length(review_on) = 10),
            created_at_ms  INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX player_assessment_player_idx ON player_assessment (player_id, created_at_ms);
        CREATE TABLE assessment_rating (
            assessment_id TEXT NOT NULL REFERENCES player_assessment (id) ON DELETE CASCADE,
            criterion     TEXT NOT NULL CHECK (length(criterion) BETWEEN 1 AND 64),
            score         INTEGER NOT NULL CHECK (score BETWEEN 1 AND 4),
            PRIMARY KEY (assessment_id, criterion)
        ) STRICT;
        CREATE TABLE assessment_observation (
            assessment_id  TEXT NOT NULL REFERENCES player_assessment (id) ON DELETE CASCADE,
            observation_id TEXT NOT NULL REFERENCES observation (id) ON DELETE RESTRICT,
            PRIMARY KEY (assessment_id, observation_id)
        ) STRICT;
        -- Objectives: baseline, target, measure and drill. Status changes are kept in the event log.
        CREATE TABLE objective (
            id            TEXT PRIMARY KEY NOT NULL,
            player_id     TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            title         TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            baseline      TEXT NOT NULL DEFAULT '' CHECK (length(baseline) <= 2000),
            target        TEXT NOT NULL CHECK (length(target) BETWEEN 1 AND 2000),
            measure       TEXT NOT NULL CHECK (length(measure) BETWEEN 1 AND 2000),
            due_on        TEXT CHECK (due_on IS NULL OR length(due_on) = 10),
            drill         TEXT NOT NULL DEFAULT '' CHECK (length(drill) <= 2000),
            status        TEXT NOT NULL CHECK (status IN ('active', 'completed', 'reopened')),
            revision      INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX objective_player_idx ON objective (player_id, created_at_ms);
        CREATE TABLE objective_event (
            seq          INTEGER PRIMARY KEY AUTOINCREMENT,
            objective_id TEXT NOT NULL REFERENCES objective (id) ON DELETE CASCADE,
            status       TEXT NOT NULL CHECK (status IN ('active', 'completed', 'reopened')),
            note         TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 2000),
            at_ms        INTEGER NOT NULL
        ) STRICT;
        CREATE TABLE objective_marker (
            objective_id TEXT NOT NULL REFERENCES objective (id) ON DELETE CASCADE,
            marker_id    TEXT NOT NULL REFERENCES film_marker (id) ON DELETE CASCADE,
            PRIMARY KEY (objective_id, marker_id)
        ) STRICT;
        "#,
    },
    Migration {
        version: 25,
        sql: r#"
        -- Practice plans and reusable templates (T22). A template has no date and no attendance.
        -- Completing a plan keeps its debrief; reopening keeps it too, so nothing is lost.
        CREATE TABLE practice_plan (
            id            TEXT PRIMARY KEY NOT NULL,
            title         TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            is_template   INTEGER NOT NULL DEFAULT 0 CHECK (is_template IN (0, 1)),
            played_on     TEXT CHECK (played_on IS NULL OR length(played_on) = 10),
            team_id       TEXT REFERENCES team (id) ON DELETE RESTRICT,
            status        TEXT NOT NULL DEFAULT 'planned' CHECK (status IN ('planned', 'completed')),
            debrief       TEXT NOT NULL DEFAULT '' CHECK (length(debrief) <= 4000),
            revision      INTEGER NOT NULL DEFAULT 1 CHECK (revision >= 1),
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL,
            CHECK (is_template = 0 OR (played_on IS NULL AND status = 'planned'))
        ) STRICT;
        CREATE INDEX practice_plan_date_idx ON practice_plan (is_template, played_on DESC, id);
        -- Ordered, timed items. Positions run 1..n with no gaps; a save replaces the whole list.
        CREATE TABLE practice_activity (
            id           TEXT PRIMARY KEY NOT NULL,
            plan_id      TEXT NOT NULL REFERENCES practice_plan (id) ON DELETE CASCADE,
            position     INTEGER NOT NULL CHECK (position >= 1),
            title        TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
            duration_min INTEGER NOT NULL CHECK (duration_min BETWEEN 0 AND 1440),
            kind         TEXT NOT NULL CHECK (kind IN ('warmup', 'drill', 'strategy', 'review', 'scrim', 'other')),
            strategy_id  TEXT REFERENCES strategy (id) ON DELETE RESTRICT,
            marker_id    TEXT REFERENCES film_marker (id) ON DELETE SET NULL,
            note         TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 2000),
            done         INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1))
        ) STRICT;
        CREATE INDEX practice_activity_plan_idx ON practice_activity (plan_id, position);
        CREATE INDEX practice_activity_strategy_idx ON practice_activity (strategy_id);
        CREATE TABLE practice_activity_player (
            activity_id TEXT NOT NULL REFERENCES practice_activity (id) ON DELETE CASCADE,
            player_id   TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            PRIMARY KEY (activity_id, player_id)
        ) STRICT;
        CREATE INDEX practice_activity_player_idx ON practice_activity_player (player_id);
        CREATE TABLE practice_attendance (
            plan_id   TEXT NOT NULL REFERENCES practice_plan (id) ON DELETE CASCADE,
            player_id TEXT NOT NULL REFERENCES player (id) ON DELETE RESTRICT,
            status    TEXT NOT NULL CHECK (status IN ('present', 'late', 'absent', 'excused')),
            PRIMARY KEY (plan_id, player_id)
        ) STRICT;
        -- Goals this practice works on. A goal can be linked here by the coach only.
        CREATE TABLE practice_plan_objective (
            plan_id      TEXT NOT NULL REFERENCES practice_plan (id) ON DELETE CASCADE,
            objective_id TEXT NOT NULL REFERENCES objective (id) ON DELETE RESTRICT,
            PRIMARY KEY (plan_id, objective_id)
        ) STRICT;
        CREATE TABLE practice_followup (
            id            TEXT PRIMARY KEY NOT NULL,
            plan_id       TEXT NOT NULL REFERENCES practice_plan (id) ON DELETE CASCADE,
            text          TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 500),
            done          INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
            created_at_ms INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX practice_followup_plan_idx ON practice_followup (plan_id, created_at_ms);
        -- Append-only status history: every completion and reopening is kept.
        CREATE TABLE practice_event (
            seq     INTEGER PRIMARY KEY AUTOINCREMENT,
            plan_id TEXT NOT NULL REFERENCES practice_plan (id) ON DELETE CASCADE,
            status  TEXT NOT NULL CHECK (status IN ('planned', 'completed')),
            at_ms   INTEGER NOT NULL
        ) STRICT;
        CREATE INDEX practice_event_plan_idx ON practice_event (plan_id, seq);
        "#,
    },
    Migration {
        version: 26,
        sql: r#"
        -- A duplicate records where it came from. The source may be deleted later, so no foreign key.
        ALTER TABLE strategy ADD COLUMN copied_from_id TEXT;
        ALTER TABLE strategy ADD COLUMN copied_from_revision INTEGER
            CHECK (copied_from_revision IS NULL OR copied_from_revision >= 1);
    "#,
    },
    Migration {
        version: 27,
        sql: r#"
        -- Images attached to a strategy (map screenshots, lineup pictures). The file lives in the
        -- assets folder under its SHA-256; a strategy can hold a given picture once.
        CREATE TABLE strategy_asset (
            id            TEXT PRIMARY KEY NOT NULL,
            strategy_id   TEXT NOT NULL REFERENCES strategy (id) ON DELETE RESTRICT,
            sha256        TEXT NOT NULL CHECK (length(sha256) = 64),
            bytes         INTEGER NOT NULL CHECK (bytes > 0),
            width         INTEGER NOT NULL CHECK (width > 0),
            height        INTEGER NOT NULL CHECK (height > 0),
            display_name  TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
            created_at_ms INTEGER NOT NULL,
            UNIQUE (strategy_id, sha256)
        ) STRICT;
    "#,
    },
    Migration {
        version: 28,
        sql: r#"
        -- A strategy can be hidden from the lists without deleting it. Its published versions and
        -- attempts stay exactly as they were; restoring it brings it back.
        ALTER TABLE strategy ADD COLUMN archived_at_ms INTEGER;
        "#,
    },
    Migration {
        version: 29,
        sql: r#"
        -- Playback kept with a match map, so a saved match plays back after its .vrf file is moved or
        -- deleted. payload_json holds the downsampled samples, deaths and plants as the reader gave them.
        -- Additive only: no existing table changes. Deleting the map or its session removes this row.
        CREATE TABLE replay_import (
            map_id       TEXT PRIMARY KEY NOT NULL REFERENCES match_map (id) ON DELETE CASCADE,
            source_name  TEXT NOT NULL,
            replay_build TEXT,
            duration_ms  INTEGER NOT NULL CHECK (duration_ms >= 0),
            payload_json TEXT NOT NULL,
            saved_at_ms  INTEGER NOT NULL
        ) STRICT;
        -- The person picked for each replay character, with the agent and team they played.
        CREATE TABLE replay_player (
            map_id         TEXT NOT NULL REFERENCES match_map (id) ON DELETE CASCADE,
            character_guid INTEGER NOT NULL CHECK (character_guid >= 0),
            name           TEXT,
            agent          TEXT,
            team           TEXT CHECK (team IN ('A', 'B')),
            PRIMARY KEY (map_id, character_guid)
        ) STRICT;
        "#,
    },
];

impl Store {
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Writes a consistent copy of the database to `dest` (which must not exist).
    pub(crate) fn vacuum_into(&self, dest: &str) -> CoreResult<()> {
        self.conn.execute("VACUUM INTO ?1", [dest])?;
        Ok(())
    }

    /// Read-only access for tests that check database rules directly.
    pub fn conn_for_tests(&self) -> &Connection {
        &self.conn
    }
}

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &std::path::Path) -> CoreResult<Self> {
        let conn = Connection::open(path)?;
        Self::from_connection(conn, MIGRATIONS)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        Self::from_connection(Connection::open_in_memory()?, MIGRATIONS)
    }

    /// Exposed so tests can run a broken migration list against a real connection.
    pub fn from_connection(conn: Connection, migrations: &[Migration]) -> CoreResult<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        conn.pragma_update(None, "busy_timeout", 2_000)?;
        // WAL is a no-op for in-memory databases and safe for files.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        migrate(&conn, migrations)?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> CoreResult<i64> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    pub fn create_strategy(&mut self, draft: StrategyDraft, now_ms: i64) -> CoreResult<Strategy> {
        let draft = draft.validated()?;
        let id = StrategyId::generate();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown,
                                   revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
            params![
                id.as_str(),
                draft.name,
                draft.map,
                draft.side.as_db_str(),
                draft.objective,
                draft.note_markdown,
                now_ms
            ],
        )?;
        tx.commit()?;
        self.get_strategy(&id)
    }

    /// Makes an independent copy of a strategy: its text, its board, and its objective. The copy
    /// starts at revision 1 with no published versions, and records the source and the source
    /// revision it was copied from. Changing either afterwards does not affect the other.
    pub fn duplicate_strategy(&mut self, source: &StrategyId, now_ms: i64) -> CoreResult<Strategy> {
        let src = self.get_strategy(source)?;
        let board = self.get_board(source)?;
        let draft = StrategyDraft {
            name: format!("{} (copy)", src.summary.name),
            map: src.summary.map.clone(),
            side: src.summary.side,
            objective: src.objective.clone(),
            note_markdown: src.note_markdown.clone(),
        }
        .validated()?;
        let id = StrategyId::generate();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown,
                                   revision, created_at_ms, updated_at_ms, copied_from_id, copied_from_revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7, ?8, ?9)",
            params![
                id.as_str(),
                draft.name,
                draft.map,
                draft.side.as_db_str(),
                draft.objective,
                draft.note_markdown,
                now_ms,
                source.as_str(),
                src.summary.revision
            ],
        )?;
        tx.commit()?;
        if let Some(board) = board {
            self.save_board(&id, 0, &board.document_json, now_ms)?;
        }
        self.get_strategy(&id)
    }

    /// Commits a draft only if the stored revision still equals `expected_revision`.
    /// A mismatch returns `StaleRevision` and writes nothing.
    pub fn save_draft(
        &mut self,
        id: &StrategyId,
        expected_revision: i64,
        draft: StrategyDraft,
        now_ms: i64,
    ) -> CoreResult<Strategy> {
        let draft = draft.validated()?;
        let tx = self.conn.transaction()?;
        let changed = tx.execute(
            "UPDATE strategy
                SET name = ?3, map = ?4, side = ?5, objective = ?6, note_markdown = ?7,
                    revision = revision + 1, updated_at_ms = ?8
              WHERE id = ?1 AND revision = ?2",
            params![
                id.as_str(),
                expected_revision,
                draft.name,
                draft.map,
                draft.side.as_db_str(),
                draft.objective,
                draft.note_markdown,
                now_ms
            ],
        )?;
        if changed == 0 {
            // Work out which error to report inside the same transaction.
            let actual = current_revision(&tx, id)?;
            return Err(match actual {
                Some(actual) => CoreError::StaleRevision {
                    expected: expected_revision,
                    actual,
                },
                None => CoreError::NotFound { entity: "strategy" },
            });
        }
        tx.commit()?;
        self.get_strategy(id)
    }

    pub fn get_strategy(&self, id: &StrategyId) -> CoreResult<Strategy> {
        self.conn
            .query_row(
                "SELECT id, name, map, side, revision, updated_at_ms, objective, note_markdown, composition_id,
                        copied_from_id, copied_from_revision
                   FROM strategy WHERE id = ?1",
                params![id.as_str()],
                |row| {
                    Ok(Strategy {
                        summary: summary_from_row(row)?,
                        objective: row.get(6)?,
                        note_markdown: row.get(7)?,
                        composition_id: row.get(8)?,
                        copied_from_id: row.get(9)?,
                        copied_from_revision: row.get(10)?,
                    })
                },
            )
            .optional()?
            .ok_or(CoreError::NotFound { entity: "strategy" })
    }

    /// Summaries, most recently changed first. Ties break on ID so paging stays stable.
    pub fn list_strategies(&self, limit: u32) -> CoreResult<Vec<StrategySummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, map, side, revision, updated_at_ms
               FROM strategy WHERE archived_at_ms IS NULL ORDER BY updated_at_ms DESC, id ASC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![i64::from(limit.clamp(1, 500))], summary_from_row)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

/// Reads columns 0..=5 (id, name, map, side, revision, updated_at_ms). A row that does not
/// decode is an error, never a silently invented value.
fn summary_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StrategySummary> {
    let id_raw: String = row.get(0)?;
    let side_raw: String = row.get(3)?;
    let id = StrategyId::parse(&id_raw).ok_or_else(|| invalid_column(0, id_raw.clone()))?;
    let side = Side::from_db_str(&side_raw).ok_or_else(|| invalid_column(3, side_raw.clone()))?;
    Ok(StrategySummary {
        id,
        name: row.get(1)?,
        map: row.get(2)?,
        side,
        revision: row.get(4)?,
        updated_at_ms: row.get(5)?,
    })
}

fn invalid_column(idx: usize, value: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        idx,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("bad stored value {value:?}"),
        )),
    )
}

fn current_revision(tx: &Transaction<'_>, id: &StrategyId) -> CoreResult<Option<i64>> {
    Ok(tx
        .query_row(
            "SELECT revision FROM strategy WHERE id = ?1",
            params![id.as_str()],
            |r| r.get(0),
        )
        .optional()?)
}

/// Applies each migration newer than `user_version`, each in its own transaction.
/// A failure rolls that step back, leaves `user_version` unchanged and reports the version.
pub fn migrate(conn: &Connection, migrations: &[Migration]) -> CoreResult<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for m in migrations.iter().filter(|m| m.version > current) {
        let step = (|| -> rusqlite::Result<()> {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(m.sql)?;
            tx.pragma_update(None, "user_version", m.version)?;
            tx.commit()
        })();
        step.map_err(|source| {
            tracing::error!(version = m.version, "schema migration failed; rolled back");
            CoreError::Migration {
                version: m.version,
                source,
            }
        })?;
    }
    Ok(())
}
