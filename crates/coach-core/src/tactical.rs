//! Persistence for a strategy's tactical board. The document is versioned JSON, validated here
//! before it is stored. A newer schema is refused, so older builds never overwrite it.

use rusqlite::{OptionalExtension, params};

use crate::error::{CoreError, CoreResult};
use crate::ids::StrategyId;
use crate::storage::Store;

pub const BOARD_SCHEMA_VERSION: i64 = 1;
pub const MAX_ENTITIES: usize = 1_000;
pub const MAX_KEYS: usize = 10_000;
pub const MAX_DURATION_MS: i64 = 3_600_000;
/// Longest activation delay or ability duration (T12). Ten minutes is far beyond any real ability.
pub const MAX_ABILITY_MS: i64 = 600_000;
pub const MAX_DOCUMENT_BYTES: usize = 2_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredBoard {
    pub revision: i64,
    pub document_json: String,
}

/// Checks the shape the UI relies on. Coordinates are finite fractions of the map in [0, 1].
pub fn validate_board_json(raw: &str) -> CoreResult<serde_json::Value> {
    if raw.len() > MAX_DOCUMENT_BYTES {
        return Err(invalid("document", "the board is too large to save"));
    }
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| invalid("document", "not valid JSON"))?;
    let version = value
        .get("schemaVersion")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| invalid("document", "missing schema version"))?;
    if version < 1 {
        return Err(invalid("document", "schema version must be 1 or higher"));
    }
    if version > BOARD_SCHEMA_VERSION {
        return Err(invalid("document", "saved by a newer version of the app"));
    }
    let markers = value
        .get("markers")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("document", "markers are missing"))?;
    let lines = optional_array(&value, "lines")?;
    let areas = optional_array(&value, "areas")?;
    if markers.len() + lines.len() + areas.len() > MAX_ENTITIES {
        return Err(invalid("document", "too many items on one board"));
    }
    for m in markers {
        check_point(m.get("position"))?;
    }
    for l in lines {
        check_point(l.get("from"))?;
        check_point(l.get("to"))?;
    }
    for a in areas {
        check_point(a.get("center"))?;
        let r = a.get("radius").and_then(serde_json::Value::as_f64);
        match r {
            Some(r) if r > 0.0 && r <= 0.5 => {}
            _ => {
                return Err(invalid(
                    "document",
                    "an area radius must be between 0 and 0.5",
                ));
            }
        }
        if let Some(ability) = a.get("ability") {
            check_ability(ability)?;
        }
    }
    if let Some(calibration) = value.get("calibration").filter(|v| !v.is_null()) {
        check_calibration(calibration)?;
    }
    if let Some(background) = value.get("background").filter(|v| !v.is_null()) {
        check_background(background)?;
    }
    for picture in optional_array(&value, "pictures")? {
        check_picture(picture)?;
    }
    if let Some(timeline) = value.get("timeline") {
        check_timeline(timeline)?;
    }
    Ok(value)
}

/// An agent ability on an area (T12). Times are whole milliseconds; an unknown duration is null.
fn check_ability(a: &serde_json::Value) -> CoreResult<()> {
    let text = |key: &str, max: usize, required: bool| -> CoreResult<()> {
        match a.get(key).and_then(serde_json::Value::as_str) {
            Some(t) if t.chars().count() <= max && (!required || !t.trim().is_empty()) => Ok(()),
            _ => Err(invalid(
                "ability",
                "an ability name, patch or note is missing or too long",
            )),
        }
    };
    text("agentName", 120, true)?;
    text("abilityName", 120, true)?;
    text("patchLabel", 120, false)?;
    text("note", 500, false)?;
    match a.get("slot").and_then(serde_json::Value::as_str) {
        Some("C" | "Q" | "E" | "X") => {}
        _ => return Err(invalid("ability", "the slot must be C, Q, E or X")),
    }
    let in_range = |v: &serde_json::Value| {
        v.as_i64()
            .is_some_and(|ms| (0..=MAX_ABILITY_MS).contains(&ms))
    };
    if !a.get("delayMs").is_some_and(in_range) {
        return Err(invalid("ability", "the delay must be 0 to 600000 ms"));
    }
    match a.get("durationMs") {
        Some(serde_json::Value::Null) => {}
        Some(v) if in_range(v) => {}
        _ => {
            return Err(invalid(
                "ability",
                "the duration must be 0 to 600000 ms, or null",
            ));
        }
    }
    for flag in ["estimate", "verified"] {
        if !a.get(flag).is_some_and(serde_json::Value::is_boolean) {
            return Err(invalid(
                "ability",
                "estimate and verified must be true or false",
            ));
        }
    }
    Ok(())
}

fn optional_array<'a>(
    value: &'a serde_json::Value,
    key: &'static str,
) -> CoreResult<&'a [serde_json::Value]> {
    match value.get(key) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| invalid("document", "a list in the board is malformed")),
    }
}

fn check_point(p: Option<&serde_json::Value>) -> CoreResult<()> {
    let x = p
        .and_then(|p| p.get("x"))
        .and_then(serde_json::Value::as_f64);
    let y = p
        .and_then(|p| p.get("y"))
        .and_then(serde_json::Value::as_f64);
    match (x, y) {
        (Some(x), Some(y)) if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => Ok(()),
        _ => Err(invalid("document", "an item is outside the map")),
    }
}

/// Map calibration (see docs/DECISIONS.md, D006). Distances are only shown when `scale` is set.
/// Facing is in degrees, 0 pointing up the image (toward the top edge) and increasing clockwise.
/// A lineup picture placed on the board: an attached picture, at a point, with a width as a
/// fraction of the map. Its height follows the picture's own shape.
fn check_picture(p: &serde_json::Value) -> CoreResult<()> {
    let id_ok = p
        .get("id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| !s.is_empty() && s.chars().count() <= 64);
    if !id_ok {
        return Err(invalid("picture", "a picture on the board has no valid id"));
    }
    check_background(&serde_json::json!({
        "assetSha256": p.get("assetSha256").cloned().unwrap_or(serde_json::Value::Null),
        "widthPx": 1,
        "heightPx": 1,
    }))
    .map_err(|_| invalid("picture", "a picture reference on the board is malformed"))?;
    check_point(p.get("position"))?;
    match p.get("width").and_then(serde_json::Value::as_f64) {
        Some(w) if w > 0.0 && w <= 1.0 => Ok(()),
        _ => Err(invalid(
            "picture",
            "a picture width must be above 0 and at most 1",
        )),
    }
}

/// The map picture behind the board: a picture attached to the strategy, by its SHA-256, at its
/// pixel size. The picture bytes are never in the board document itself.
fn check_background(b: &serde_json::Value) -> CoreResult<()> {
    let sha = b
        .get("assetSha256")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if sha.len() != 64
        || !sha
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(invalid(
            "background",
            "the map picture reference is malformed",
        ));
    }
    for key in ["widthPx", "heightPx"] {
        match b.get(key).and_then(serde_json::Value::as_i64) {
            Some(v) if (1..=20_000).contains(&v) => {}
            _ => {
                return Err(invalid(
                    "background",
                    "the map picture size is out of range",
                ));
            }
        }
    }
    Ok(())
}

fn check_calibration(c: &serde_json::Value) -> CoreResult<()> {
    let text = |key: &str, max: usize| -> CoreResult<()> {
        match c.get(key).and_then(serde_json::Value::as_str) {
            Some(t) if !t.trim().is_empty() && t.chars().count() <= max => Ok(()),
            _ => Err(invalid(
                "calibration",
                "a calibration text field is missing or too long",
            )),
        }
    };
    let whole = |key: &str, min: i64, max: i64| -> CoreResult<()> {
        match c.get(key).and_then(serde_json::Value::as_i64) {
            Some(v) if (min..=max).contains(&v) => Ok(()),
            _ => Err(invalid(
                "calibration",
                "a calibration number is out of range",
            )),
        }
    };
    text("mapId", 64)?;
    whole("mapRevision", 1, 1_000_000)?;
    whole("floor", 0, 20)?;
    whole("imageWidthPx", 1, 20_000)?;
    whole("imageHeightPx", 1, 20_000)?;
    match c.get("scaleMetresPerPixel") {
        None | Some(serde_json::Value::Null) => {}
        Some(v) => match v.as_f64() {
            Some(m) if m.is_finite() && m > 0.0 && m <= 100.0 => {}
            _ => {
                return Err(invalid(
                    "calibration",
                    "the scale must be a positive number of metres per pixel",
                ));
            }
        },
    }
    text("scaleSource", 200)?;
    match c.get("scaleConfidence").and_then(serde_json::Value::as_str) {
        Some("high" | "medium" | "low" | "unknown") => {}
        _ => {
            return Err(invalid(
                "calibration",
                "scale confidence must be high, medium, low or unknown",
            ));
        }
    }
    match c.get("facingDegrees").and_then(serde_json::Value::as_f64) {
        Some(d) if d.is_finite() && (0.0..360.0).contains(&d) => Ok(()),
        _ => Err(invalid(
            "calibration",
            "facing must be a number of degrees from 0 up to 360",
        )),
    }
}

/// Timeline keys are whole milliseconds, strictly increasing per track, inside the duration.
fn check_timeline(timeline: &serde_json::Value) -> CoreResult<()> {
    let duration = timeline
        .get("durationMs")
        .and_then(serde_json::Value::as_i64)
        .ok_or_else(|| invalid("document", "the timeline duration is missing"))?;
    if !(0..=MAX_DURATION_MS).contains(&duration) {
        return Err(invalid("document", "the timeline duration is out of range"));
    }
    let tracks = timeline
        .get("tracks")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("document", "timeline tracks are missing"))?;
    let mut total_keys = 0usize;
    let mut keyed: std::collections::HashMap<&str, Option<(&str, i64)>> =
        std::collections::HashMap::new();
    for track in tracks {
        let entity = track
            .get("entityId")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| invalid("document", "a track has no item"))?;
        let sync = match track.get("sync") {
            None | Some(serde_json::Value::Null) => None,
            Some(v) => {
                let target = v
                    .get("entityId")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| invalid("document", "a sync point has no item"))?;
                let at = v
                    .get("atMs")
                    .and_then(serde_json::Value::as_i64)
                    .filter(|t| (0..=duration).contains(t))
                    .ok_or_else(|| invalid("document", "a sync time is outside the timeline"))?;
                Some((target, at))
            }
        };
        keyed.insert(entity, sync);
        let keys = track
            .get("keys")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| invalid("document", "a track has no keys"))?;
        total_keys += keys.len();
        let mut previous: Option<i64> = None;
        for k in keys {
            let at = k.get("atMs").and_then(serde_json::Value::as_i64);
            match at {
                Some(t) if (0..=duration).contains(&t) && previous.is_none_or(|p| t > p) => {
                    previous = Some(t)
                }
                _ => {
                    return Err(invalid(
                        "document",
                        "keyframes must be in order inside the timeline",
                    ));
                }
            }
            check_point(k.get("position"))?;
        }
    }
    if total_keys > MAX_KEYS {
        return Err(invalid("document", "too many keyframes on one board"));
    }
    check_sync(&keyed)?;
    check_stages(timeline.get("stages"), duration)?;
    Ok(())
}

/// A sync point must point at a keyed track, and following sync points must end at a track with
/// none. A cycle would leave the start times undefined, so it is refused.
fn check_sync(keyed: &std::collections::HashMap<&str, Option<(&str, i64)>>) -> CoreResult<()> {
    for &start in keyed.keys() {
        let mut seen = std::collections::HashSet::new();
        let mut current = start;
        while let Some(Some((target, _))) = keyed.get(current) {
            if !keyed.contains_key(target) {
                return Err(invalid(
                    "document",
                    "a sync point refers to an item with no keys",
                ));
            }
            if !seen.insert(current) || *target == start {
                return Err(invalid("document", "sync points form a loop"));
            }
            current = target;
        }
    }
    Ok(())
}

/// Stages are named, ordered, non-overlapping and inside the timeline.
fn check_stages(stages: Option<&serde_json::Value>, duration: i64) -> CoreResult<()> {
    let Some(list) = stages else { return Ok(()) };
    let list = list
        .as_array()
        .ok_or_else(|| invalid("document", "stages must be a list"))?;
    if list.len() > 50 {
        return Err(invalid("document", "too many stages"));
    }
    let mut previous_end = 0i64;
    for stage in list {
        let name = stage
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if name.trim().is_empty() || name.chars().count() > 64 {
            return Err(invalid(
                "document",
                "every stage needs a name of at most 64 characters",
            ));
        }
        let start = stage.get("startMs").and_then(serde_json::Value::as_i64);
        let end = stage.get("endMs").and_then(serde_json::Value::as_i64);
        match (start, end) {
            (Some(a), Some(b)) if a >= previous_end && b > a && b <= duration => previous_end = b,
            _ => {
                return Err(invalid(
                    "document",
                    "stages must be in order, not overlap, and fit the timeline",
                ));
            }
        }
    }
    Ok(())
}

fn invalid(field: &'static str, reason: &str) -> CoreError {
    CoreError::Validation {
        field,
        reason: reason.to_owned(),
    }
}

impl Store {
    pub fn get_board(&self, strategy: &StrategyId) -> CoreResult<Option<StoredBoard>> {
        Ok(self
            .conn()
            .query_row(
                "SELECT revision, document_json FROM tactical_document WHERE strategy_id = ?1",
                params![strategy.as_str()],
                |r| {
                    Ok(StoredBoard {
                        revision: r.get(0)?,
                        document_json: r.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Creates or updates the board. `expected_revision` is 0 for the first save.
    /// A mismatch returns `StaleRevision` and writes nothing.
    pub fn save_board(
        &mut self,
        strategy: &StrategyId,
        expected_revision: i64,
        document_json: &str,
        now_ms: i64,
    ) -> CoreResult<StoredBoard> {
        let value = validate_board_json(document_json)?;
        let version = value
            .get("schemaVersion")
            .and_then(serde_json::Value::as_i64)
            .unwrap_or(1);
        // A map picture must be attached to this strategy, so that backups carry its bytes.
        let mut used: Vec<&str> = Vec::new();
        if let Some(sha) = value
            .get("background")
            .and_then(|b| b.get("assetSha256"))
            .and_then(serde_json::Value::as_str)
        {
            used.push(sha);
        }
        for picture in optional_array(&value, "pictures")? {
            if let Some(sha) = picture
                .get("assetSha256")
                .and_then(serde_json::Value::as_str)
            {
                used.push(sha);
            }
        }
        for sha in used {
            let attached: i64 = self.conn().query_row(
                "SELECT COUNT(*) FROM strategy_asset WHERE strategy_id = ?1 AND sha256 = ?2",
                params![strategy.as_str(), sha],
                |r| r.get(0),
            )?;
            if attached == 0 {
                return Err(invalid(
                    "picture",
                    "attach each picture to this strategy before using it on the board",
                ));
            }
        }
        let tx = self.conn_mut().transaction()?;
        let owner: Option<String> = tx
            .query_row(
                "SELECT id FROM strategy WHERE id = ?1",
                params![strategy.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        if owner.is_none() {
            return Err(CoreError::NotFound { entity: "strategy" });
        }
        let current: Option<i64> = tx
            .query_row(
                "SELECT revision FROM tactical_document WHERE strategy_id = ?1",
                params![strategy.as_str()],
                |r| r.get(0),
            )
            .optional()?;
        let actual = current.unwrap_or(0);
        if actual != expected_revision {
            return Err(CoreError::StaleRevision {
                expected: expected_revision,
                actual,
            });
        }
        let new_revision = actual + 1;
        tx.execute(
            "INSERT INTO tactical_document (strategy_id, schema_version, document_json, revision, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (strategy_id) DO UPDATE SET
                schema_version = excluded.schema_version,
                document_json = excluded.document_json,
                revision = excluded.revision,
                updated_at_ms = excluded.updated_at_ms",
            params![strategy.as_str(), version, document_json, new_revision, now_ms],
        )?;
        tx.commit()?;
        Ok(StoredBoard {
            revision: new_revision,
            document_json: document_json.to_owned(),
        })
    }
}
