//! Seeds a workspace database with synthetic data at the brief's scale, then times core reads.
//!
//! Usage:
//!   cargo run --release -p coach-core --example synthetic_scale -- seed <db path>
//!   cargo run --release -p coach-core --example synthetic_scale -- bench <db path> [runs]
//!
//! Only synthetic names are written ("Synthetic strategy 0001" and so on). No real player or
//! student data is used. `seed` refuses to write into a database that already has strategies, so
//! it never mixes synthetic rows into a real workspace.

use std::path::{Path, PathBuf};
use std::time::Instant;

use coach_core::Store;
use coach_core::analytics::AnalyticsFilter;
use rusqlite::{Connection, params};

const STRATEGIES: u32 = 5_000;
const NOTES: u32 = 10_000;
const SESSIONS: u32 = 100;
const MAPS_PER_SESSION: u32 = 10; // 1,000 maps
const ROUNDS_PER_MAP: u32 = 20; // 20,000 rounds
const ATTEMPTS: u32 = 10_000;
const MAPS: [&str; 7] = [
    "Ascent", "Bind", "Haven", "Split", "Icebox", "Breeze", "Fracture",
];

fn hex_id(prefix: &str, n: u32) -> String {
    format!("{prefix}_{n:032x}")
}

fn seed(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    // Opening through Store runs the migrations, so the schema matches the app exactly.
    drop(Store::open(path)?);
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "foreign_keys", true)?;
    let existing: i64 = conn.query_row("SELECT count(*) FROM strategy", [], |r| r.get(0))?;
    if existing > 0 {
        return Err("refusing to seed: the database already has strategies".into());
    }
    let started = Instant::now();
    let tx = conn.transaction()?;
    let now: i64 = 1_767_000_000_000;
    {
        let mut strategy = tx.prepare(
            "INSERT INTO strategy (id, name, map, side, objective, note_markdown, revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
        )?;
        for n in 1..=STRATEGIES {
            let side = if n % 2 == 0 { "attack" } else { "defense" };
            strategy.execute(params![
                hex_id("str", n),
                format!("Synthetic strategy {n:04}"),
                MAPS[(n as usize) % MAPS.len()],
                side,
                format!("Synthetic objective {n:04}"),
                "Synthetic note text for benchmarking.",
                now + i64::from(n),
            ])?;
        }
        let mut note = tx.prepare(
            "INSERT INTO note (id, kind, title, body, revision, created_at_ms, updated_at_ms)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
        )?;
        for n in 1..=NOTES {
            let kind = if n % 4 == 0 { "idea" } else { "note" };
            note.execute(params![
                hex_id("not", n),
                kind,
                format!("Synthetic note {n:05}"),
                format!("Synthetic body {n:05} mentions rotate, eco and retake for benchmarking."),
                now + i64::from(n),
            ])?;
        }
        let mut session = tx.prepare(
            "INSERT INTO match_session (id, name, opponent, kind, played_on, created_at_ms)
             VALUES (?1, ?2, ?3, 'scrim', '2026-12-01', ?4)",
        )?;
        let mut map = tx.prepare(
            "INSERT INTO match_map (id, session_id, map_no, map_name, completed)
             VALUES (?1, ?2, ?3, ?4, 1)",
        )?;
        let mut round = tx.prepare(
            "INSERT INTO match_round (map_id, round_no, outcome, revision, updated_at_ms, side)
             VALUES (?1, ?2, ?3, 1, ?4, ?5)",
        )?;
        let mut map_no_global = 0u32;
        for s in 1..=SESSIONS {
            let sid = hex_id("ses", s);
            session.execute(params![
                sid,
                format!("Synthetic scrim {s:03}"),
                "Synthetic opponent",
                now
            ])?;
            for m in 1..=MAPS_PER_SESSION {
                map_no_global += 1;
                let mid = hex_id("map", map_no_global);
                map.execute(params![
                    mid,
                    sid,
                    m,
                    MAPS[(map_no_global as usize) % MAPS.len()]
                ])?;
                for r in 1..=ROUNDS_PER_MAP {
                    let outcome = if (r + m) % 3 == 0 { "loss" } else { "win" };
                    let side = if r <= 10 { "attack" } else { "defense" };
                    round.execute(params![mid, r, outcome, now, side])?;
                }
            }
        }
        // 10,000 attempts: every one has a strategy, and every other one is linked to a round.
        let mut attempt = tx.prepare(
            "INSERT INTO strategy_attempt (id, strategy_id, map_id, round_no, call_order, kind,
                stage_reached, execution_outcome, objective_achieved, site_taken, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, 1, 'primary', ?5, ?6, ?7, ?8, ?9)",
        )?;
        for n in 1..=ATTEMPTS {
            let strategy_id = hex_id("str", (n % STRATEGIES) + 1);
            // Each linked attempt gets its own round: the table allows one attempt per round.
            let (map_id, round_no) = if n % 2 == 0 {
                let k = n / 2 - 1; // 0..5000, so every (map, round) pair below is unique
                (
                    Some(hex_id("map", (k % (SESSIONS * MAPS_PER_SESSION)) + 1)),
                    Some(i64::from((k / (SESSIONS * MAPS_PER_SESSION)) + 1)),
                )
            } else {
                (None, None)
            };
            let execution = ["executed", "partial", "failed", "unknown"][(n % 4) as usize];
            attempt.execute(params![
                hex_id("att", n),
                strategy_id,
                map_id,
                round_no,
                if n % 3 == 0 { "site" } else { "mid" },
                execution,
                i64::from(n % 3 != 0),
                i64::from(n % 5 != 0),
                now + i64::from(n),
            ])?;
        }
    }
    tx.commit()?;
    println!(
        "seeded {STRATEGIES} strategies, {NOTES} notes, {} maps, {} rounds in {:.2} s",
        SESSIONS * MAPS_PER_SESSION,
        SESSIONS * MAPS_PER_SESSION * ROUNDS_PER_MAP,
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1_000.0
}

fn bench(path: &Path, runs: u32) -> Result<(), Box<dyn std::error::Error>> {
    let store = Store::open(path)?;
    let filter = AnalyticsFilter::default();
    let mut lines: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut time = |label: &'static str,
                    f: &mut dyn FnMut() -> Result<(), Box<dyn std::error::Error>>|
     -> Result<(), Box<dyn std::error::Error>> {
        let mut samples = Vec::new();
        for _ in 0..runs {
            let t = Instant::now();
            f()?;
            samples.push(ms(t.elapsed()));
        }
        lines.push((label, samples));
        Ok(())
    };
    time("list 200 strategy summaries", &mut || {
        store.list_strategies(200)?;
        Ok(())
    })?;
    time("search notes for a term", &mut || {
        store.list_notes(Some("rotate"), None)?;
        Ok(())
    })?;
    time("read one strategy", &mut || {
        let id = coach_core::StrategyId::parse(&hex_id("str", 2_500)).ok_or("bad id")?;
        store.get_strategy(&id)?;
        Ok(())
    })?;
    let facts = store.attempt_facts(&filter)?.len();
    println!("attempt facts returned: {facts}");
    time("analytics attempt facts (all)", &mut || {
        store.attempt_facts(&filter)?;
        Ok(())
    })?;
    time("analytics map rates (all)", &mut || {
        store.rate_facts(&filter)?;
        Ok(())
    })?;
    time("analytics mistake tag counts", &mut || {
        store.mistake_tag_counts(&filter)?;
        Ok(())
    })?;
    for (label, mut s) in lines {
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = s[s.len() / 2];
        let max = s[s.len() - 1];
        println!("{label:<34} runs {runs}  median {median:8.2} ms  max {max:8.2} ms");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let path = PathBuf::from(
        args.get(2)
            .ok_or("usage: synthetic_scale seed|bench <db path> [runs]")?,
    );
    match args.get(1).map(String::as_str) {
        Some("seed") => seed(&path),
        Some("bench") => {
            let runs = args.get(3).and_then(|r| r.parse().ok()).unwrap_or(5);
            bench(&path, runs)
        }
        _ => Err("usage: synthetic_scale seed|bench <db path> [runs]".into()),
    }
}
