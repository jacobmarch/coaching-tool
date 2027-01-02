//! Domain types, validation and SQLite persistence for the coaching workspace.
//!
//! This crate has no Tauri dependency so its tests run without WebKit or a
//! window. The Tauri shell in `src-tauri` depends on it and only adds commands.

pub mod agent_import;
pub mod analytics;
pub mod assets;
pub mod attempts;
pub mod backup;
pub mod composition;
mod composition_storage;
pub mod development;
pub mod error;
pub mod export;
pub mod export_pdf;
pub mod film;
pub mod ids;
mod match_storage;
pub use agent_import::{ImportReport, LineProblem, parse_lines};
pub use match_storage::{MapImpact, SessionImpact, SessionRow};
pub mod matches;
pub mod notes;
pub mod observations;
pub mod ocr;
pub mod picture;
pub mod practice;
mod record_delete;
pub mod replay;
pub mod roster;
mod roster_storage;
pub mod round_detail;
pub mod scoreboard;
pub mod scoreboard_store;
pub mod search;
pub mod startup;
pub mod storage;
pub mod strategy;
pub mod tactical;
pub mod versions;

pub use composition::{Composition, CompositionKind, Warning};
pub use error::{CoreError, CoreResult, WireError};
pub use ids::StrategyId;
pub use roster::{
    Membership, Player, PlayerImpact, Role, RosterEntry, Season, SeasonImpact, TeamImpact,
};
pub use storage::Store;
pub use strategy::{Side, Strategy, StrategyDraft, StrategySummary};
