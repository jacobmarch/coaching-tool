//! IPC commands for compositions and the catalog (T09). Thin wrappers over `coach-core`.

use coach_core::composition::{AbilityChange, Warning};
use coach_core::{Composition, CompositionKind, WireError};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::worker::DbWorker;

type R<T> = Result<T, WireError>;

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogReply {
    pub patches: Vec<(String, String)>,
    pub agents: Vec<(String, String, String)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompReply {
    pub composition: Composition,
    pub warnings: Vec<Warning>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwapReply {
    pub composition: Composition,
    pub change: AbilityChange,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewComp {
    pub name: String,
    pub map: String,
    pub kind: CompositionKind,
    pub patch_id: String,
}

#[tauri::command]
pub async fn comp_seed_synthetic(db: State<'_, DbWorker>) -> R<bool> {
    db.run(|s| s.seed_synthetic_catalog())
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_catalog(db: State<'_, DbWorker>) -> R<CatalogReply> {
    db.run(|s| s.catalog())
        .await
        .map(|(patches, agents)| CatalogReply { patches, agents })
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_list(
    db: State<'_, DbWorker>,
    map: String,
) -> R<Vec<(String, String, CompositionKind)>> {
    db.run(move |s| s.list_compositions(&map))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_create(db: State<'_, DbWorker>, input: NewComp) -> R<String> {
    let now = now_ms();
    db.run(move |s| s.create_composition(&input.name, &input.map, input.kind, &input.patch_id, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_get(db: State<'_, DbWorker>, id: String) -> R<CompReply> {
    db.run(move |s| {
        let composition = s.get_composition(&id)?;
        let warnings = s.composition_warnings(&id)?;
        Ok(CompReply {
            composition,
            warnings,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_set_slot(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    slot_no: u8,
    player_id: Option<String>,
    agent_id: Option<String>,
) -> R<CompReply> {
    let now = now_ms();
    db.run(move |s| {
        let composition = s.set_slot(
            &id,
            expected_revision,
            slot_no,
            player_id.as_deref(),
            agent_id.as_deref(),
            now,
        )?;
        let warnings = s.composition_warnings(&id)?;
        Ok(CompReply {
            composition,
            warnings,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_publish(db: State<'_, DbWorker>, id: String, expected_revision: i64) -> R<i64> {
    let now = now_ms();
    db.run(move |s| s.publish_composition(&id, expected_revision, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_copy(db: State<'_, DbWorker>, id: String, name: String) -> R<String> {
    let now = now_ms();
    db.run(move |s| s.copy_composition(&id, &name, now))
        .await
        .map_err(|e| e.to_wire())
}

#[tauri::command]
pub async fn comp_swap_agent(
    db: State<'_, DbWorker>,
    id: String,
    expected_revision: i64,
    slot_no: u8,
    agent_id: String,
) -> R<SwapReply> {
    let now = now_ms();
    db.run(move |s| {
        let (composition, change) =
            s.swap_agent(&id, expected_revision, slot_no, &agent_id, now)?;
        Ok(SwapReply {
            composition,
            change,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

/// Imports agents from text, one per line: `Name | role | patch | source | confidence`.
#[tauri::command]
pub async fn comp_import_agents(
    text: String,
    db: State<'_, DbWorker>,
) -> R<coach_core::ImportReport> {
    let (lines, bad) = coach_core::parse_lines(&text).map_err(|e| e.to_wire())?;
    db.run(move |s| s.import_agent_lines(&lines, bad))
        .await
        .map_err(|e| e.to_wire())
}

/// Fixes a typo in an agent's name without touching published versions.
#[tauri::command]
pub async fn comp_rename_agent(agent_id: String, name: String, db: State<'_, DbWorker>) -> R<()> {
    db.run(move |s| coach_core::agent_import::rename_agent(s, &agent_id, &name))
        .await
        .map_err(|e| e.to_wire())
}
