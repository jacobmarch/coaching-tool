//! Tauri shell: opens the local workspace database, starts the database worker and
//! registers the narrow command set. Domain logic lives in the `coach-core` crate.

mod commands;
mod worker;

use std::path::PathBuf;

use coach_core::Store;
use tauri::Manager;
use worker::DbWorker;

const DB_FILE: &str = "workspace.sqlite3";

fn database_path(app: &tauri::App) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join(DB_FILE))
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    tauri::Builder::default()
        .setup(|app| {
            let path = database_path(app)?;
            let store = Store::open(&path)?;
            let worker = DbWorker::spawn(store)?;
            app.manage(worker);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::strategy_list,
            commands::strategy_get,
            commands::strategy_create,
            commands::strategy_save_draft,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the coaching workspace");
}
