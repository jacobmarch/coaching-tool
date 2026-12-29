//! Scoreboard import, slice 1: parse pasted or CSV text and validate each player line.
//! Nothing here writes to the database. A preview is a pure function of the text, so a bad paste
//! can be inspected and discarded without any change to stored records.
//!
//! Unknown or blank cells stay `None` (unavailable), a typed `0` is `Some(0)` (a known zero),
//! and percentages must carry an explicit `%` so that `0.72` cannot be mistaken for 0.72%.

use serde::Serialize;

use crate::error::{CoreError, CoreResult};

/// Largest accepted paste, and the most player lines a single batch may hold.
pub const MAX_BYTES: usize = 200_000;
pub const MAX_LINES: usize = 500;

/// Canonical fields a scoreboard line can carry. Header names map to these by normalized name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Kills,
    Deaths,
    Assists,
    RoundsPlayed,
    Damage,
    CombatScore,
    KastRounds,
    FirstKills,
    FirstDeaths,
    KastPercent,
}

impl Field {
    /// Header names that map to this field, after normalizing (lowercase, letters and digits only).
    fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Kills => &["k", "kills", "kill"],
            Self::Deaths => &["d", "deaths", "death"],
            Self::Assists => &["a", "assists", "assist"],
            Self::RoundsPlayed => &["rounds", "roundsplayed", "rnd"],
            Self::Damage => &["dmg", "damage", "damagedealt"],
            Self::CombatScore => &["acs", "combatscore", "score"],
            Self::KastRounds => &["kastrounds"],
            Self::FirstKills => &["fk", "firstkills", "firstkill"],
            Self::FirstDeaths => &["fd", "firstdeaths", "firstdeath"],
            Self::KastPercent => &["kast", "kastpercent"],
        }
    }
}

pub const ALL_FIELDS: [Field; 10] = [
    Field::Kills,
    Field::Deaths,
    Field::Assists,
    Field::RoundsPlayed,
    Field::Damage,
    Field::CombatScore,
    Field::KastRounds,
    Field::FirstKills,
    Field::FirstDeaths,
    Field::KastPercent,
];

/// A parsed grid: the first non-blank line is the header, the rest are rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub delimiter: char,
    pub headers: Vec<String>,
    /// Each row with its 1-based line number in the pasted text.
    pub rows: Vec<(usize, Vec<String>)>,
}

/// A problem with one cell or line. Line numbers are 1-based in the pasted text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineProblem {
    pub line: usize,
    pub column: Option<String>,
    pub message: String,
}

/// One player line after validation. `None` means unavailable, never zero.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreLine {
    pub line: usize,
    pub player: String,
    pub kills: Option<i64>,
    pub deaths: Option<i64>,
    pub assists: Option<i64>,
    pub rounds_played: Option<i64>,
    pub damage: Option<i64>,
    pub combat_score: Option<i64>,
    pub kast_rounds: Option<i64>,
    pub first_kills: Option<i64>,
    pub first_deaths: Option<i64>,
    /// Stored as a fraction in 0..=1, from an input written with an explicit `%`.
    pub kast_fraction: Option<f64>,
}

/// The preview a coach sees before anything is written.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub delimiter: String,
    pub headers: Vec<String>,
    /// Headers that matched no known field. They are kept in the paste but not imported.
    pub unmapped_headers: Vec<String>,
    pub lines: Vec<ScoreLine>,
    pub problems: Vec<LineProblem>,
    pub mapped_fields: Vec<String>,
}

fn normalize(header: &str) -> String {
    header
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Splits one line into cells. A comma or tab outside double quotes separates cells; `""` inside
/// quotes is a literal quote.
fn split_cells(line: &str, delimiter: char) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (d, false) if d == delimiter => cells.push(std::mem::take(&mut cur)),
            (other, _) => cur.push(other),
        }
    }
    cells.push(cur);
    cells.into_iter().map(|c| c.trim().to_owned()).collect()
}

/// Parses pasted or CSV text. Tab-separated text (what a spreadsheet copy gives) is detected by a
/// tab in the header line; otherwise the text is comma-separated.
pub fn parse_table(text: &str) -> CoreResult<Table> {
    if text.len() > MAX_BYTES {
        return Err(CoreError::Validation {
            field: "text",
            reason: format!("paste is larger than {MAX_BYTES} bytes"),
        });
    }
    let numbered: Vec<(usize, &str)> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| (i + 1, l))
        .collect();
    let Some(&(_, header_line)) = numbered.first() else {
        return Err(CoreError::Validation {
            field: "text",
            reason: "nothing to import: the text is empty".into(),
        });
    };
    let delimiter = if header_line.contains('\t') {
        '\t'
    } else {
        ','
    };
    let headers = split_cells(header_line, delimiter);
    if numbered.len() - 1 > MAX_LINES {
        return Err(CoreError::Validation {
            field: "text",
            reason: format!("more than {MAX_LINES} player lines in one batch"),
        });
    }
    let rows = numbered[1..]
        .iter()
        .map(|(n, l)| (*n, split_cells(l, delimiter)))
        .collect();
    Ok(Table {
        delimiter,
        headers,
        rows,
    })
}

/// Parses one cell as a whole count. Blank or dash means unavailable. Negative and fractional
/// values are refused.
fn count(raw: &str) -> Result<Option<i64>, String> {
    let t = raw.trim();
    if t.is_empty() || t == "-" || t == "\u{2014}" {
        return Ok(None);
    }
    if !t.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("'{t}' is not a whole number of zero or more"));
    }
    t.parse::<i64>()
        .map(Some)
        .map_err(|_| format!("'{t}' is too large"))
}

/// Parses a percentage with an explicit `%` into a fraction in 0..=1.
fn percent(raw: &str) -> Result<Option<f64>, String> {
    let t = raw.trim();
    if t.is_empty() || t == "-" || t == "\u{2014}" {
        return Ok(None);
    }
    let Some(number) = t.strip_suffix('%') else {
        return Err(format!("'{t}' needs an explicit % sign, for example 72%"));
    };
    let value: f64 = number
        .trim()
        .parse()
        .map_err(|_| format!("'{t}' is not a percentage"))?;
    if !(0.0..=100.0).contains(&value) {
        return Err(format!("'{t}' is outside 0% to 100%"));
    }
    Ok(Some(value / 100.0))
}

/// Maps headers to fields. Returns the field for each column, or None for unmapped columns.
fn map_headers(headers: &[String]) -> Vec<Option<Field>> {
    headers
        .iter()
        .map(|h| {
            let n = normalize(h);
            ALL_FIELDS
                .iter()
                .copied()
                .find(|f| f.aliases().contains(&n.as_str()))
        })
        .collect()
}

/// Builds the preview with automatic header mapping. See `preview_with_mapping`.
pub fn preview(text: &str) -> CoreResult<Preview> {
    preview_with_mapping(text, &[])
}

/// Builds the preview. `overrides` maps a header to a field, or to None to ignore that column, and
/// wins over the automatic mapping. The player column is the first header whose normalized name is
/// `player` or `name`. A batch with no player column is refused.
pub fn preview_with_mapping(
    text: &str,
    overrides: &[(String, Option<Field>)],
) -> CoreResult<Preview> {
    let table = parse_table(text)?;
    let player_col = table
        .headers
        .iter()
        .position(|h| matches!(normalize(h).as_str(), "player" | "name"))
        .ok_or(CoreError::Validation {
            field: "headers",
            reason: "no player column: add a header named Player".into(),
        })?;
    let mut fields = map_headers(&table.headers);
    for (i, header) in table.headers.iter().enumerate() {
        if let Some((_, chosen)) = overrides.iter().find(|(h, _)| h == header) {
            fields[i] = *chosen;
        }
    }
    let unmapped_headers = table
        .headers
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != player_col && fields[*i].is_none())
        .map(|(_, h)| h.clone())
        .collect();
    let mapped_fields = fields.iter().flatten().map(|f| format!("{f:?}")).collect();

    let mut lines = Vec::new();
    let mut problems = Vec::new();
    let mut seen_players: Vec<String> = Vec::new();

    for (line, cells) in &table.rows {
        if cells.len() != table.headers.len() {
            problems.push(LineProblem {
                line: *line,
                column: None,
                message: format!(
                    "has {} cells but the header has {}",
                    cells.len(),
                    table.headers.len()
                ),
            });
            continue;
        }
        let player = cells[player_col].clone();
        if player.is_empty() {
            problems.push(LineProblem {
                line: *line,
                column: Some(table.headers[player_col].clone()),
                message: "player name is empty".into(),
            });
            continue;
        }
        if seen_players.iter().any(|p| p.eq_ignore_ascii_case(&player)) {
            problems.push(LineProblem {
                line: *line,
                column: Some(table.headers[player_col].clone()),
                message: format!("'{player}' appears twice in this paste"),
            });
            continue;
        }
        seen_players.push(player.clone());

        let mut sl = ScoreLine {
            line: *line,
            player,
            kills: None,
            deaths: None,
            assists: None,
            rounds_played: None,
            damage: None,
            combat_score: None,
            kast_rounds: None,
            first_kills: None,
            first_deaths: None,
            kast_fraction: None,
        };
        let mut line_ok = true;
        for (i, field) in fields.iter().enumerate() {
            let Some(field) = field else { continue };
            let raw = &cells[i];
            let header = table.headers[i].clone();
            let result: Result<(), String> = match field {
                Field::KastPercent => percent(raw).map(|v| sl.kast_fraction = v),
                other => count(raw).map(|v| match other {
                    Field::Kills => sl.kills = v,
                    Field::Deaths => sl.deaths = v,
                    Field::Assists => sl.assists = v,
                    Field::RoundsPlayed => sl.rounds_played = v,
                    Field::Damage => sl.damage = v,
                    Field::CombatScore => sl.combat_score = v,
                    Field::KastRounds => sl.kast_rounds = v,
                    Field::FirstKills => sl.first_kills = v,
                    Field::FirstDeaths => sl.first_deaths = v,
                    Field::KastPercent => {}
                }),
            };
            if let Err(message) = result {
                line_ok = false;
                problems.push(LineProblem {
                    line: *line,
                    column: Some(header),
                    message,
                });
            }
        }
        if line_ok {
            lines.push(sl);
        }
    }

    Ok(Preview {
        delimiter: if table.delimiter == '\t' {
            "tab".into()
        } else {
            "comma".into()
        },
        headers: table.headers,
        unmapped_headers,
        lines,
        problems,
        mapped_fields,
    })
}

/// Where one scoreboard name points on the roster.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PlayerMatch {
    /// Exactly one roster player, by name or by a saved alias.
    Matched { player_id: String, via: String },
    /// More than one roster player fits. The coach must choose.
    Ambiguous { player_ids: Vec<String> },
    /// No roster player fits. The coach may choose one or create a player; nothing is created here.
    Unmatched,
}

/// Normalized key for name comparison: letters and digits, lowercased.
pub fn name_key(name: &str) -> String {
    normalize(name)
}

/// Matches scoreboard names to the roster. `roster` is (player id, display name). `aliases` is
/// (normalized alias, player id). A saved alias wins over a name match. Two roster players with the
/// same key are reported as ambiguous, never silently picked.
pub fn match_players(
    names: &[String],
    roster: &[(String, String)],
    aliases: &[(String, String)],
) -> Vec<PlayerMatch> {
    names
        .iter()
        .map(|name| {
            let key = name_key(name);
            if let Some((_, id)) = aliases.iter().find(|(a, _)| *a == key) {
                return PlayerMatch::Matched {
                    player_id: id.clone(),
                    via: "alias".into(),
                };
            }
            let hits: Vec<String> = roster
                .iter()
                .filter(|(_, display)| name_key(display) == key)
                .map(|(id, _)| id.clone())
                .collect();
            match hits.len() {
                0 => PlayerMatch::Unmatched,
                1 => PlayerMatch::Matched {
                    player_id: hits[0].clone(),
                    via: "name".into(),
                },
                _ => PlayerMatch::Ambiguous { player_ids: hits },
            }
        })
        .collect()
}

/// The downloadable CSV template: the header names the import recognizes, with no rows. A blank
/// cell is unavailable, and a typed 0 is a known zero. Percentages need a % sign.
pub const TEMPLATE_CSV: &str =
    "Player,Kills,Deaths,Assists,Rounds,Damage,ACS,KAST rounds,First kills,First deaths,KAST\n";

/// Outcome of a map from the round scores. Decision D007: equal scores on a map marked complete
/// are a draw, which counts as neither a win nor a loss. Equal scores on an unfinished map just
/// mean it is unfinished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MapResult {
    Win,
    Loss,
    Draw,
    Unfinished,
}

pub fn map_result(ours: i64, theirs: i64, complete: bool) -> MapResult {
    match ours.cmp(&theirs) {
        std::cmp::Ordering::Greater => MapResult::Win,
        std::cmp::Ordering::Less => MapResult::Loss,
        std::cmp::Ordering::Equal if complete => MapResult::Draw,
        std::cmp::Ordering::Equal => MapResult::Unfinished,
    }
}

/// Decision D008: compare an imported map score with the recorded round score only where both are
/// known. A difference is a warning with both numbers. It never blocks a commit or changes rounds.
pub fn total_mismatch(
    recorded: Option<(i64, i64)>,
    imported: Option<(i64, i64)>,
) -> Option<String> {
    let (Some(r), Some(i)) = (recorded, imported) else {
        return None;
    };
    (r != i).then(|| {
        format!(
            "Imported score {}-{} does not match the recorded {}-{}. Both are kept.",
            i.0, i.1, r.0, r.1
        )
    })
}
