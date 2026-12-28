//! Reports whether the workspace opened at launch. The UI reads this once, before any database
//! command, and shows a recovery screen when it did not open.

use coach_core::startup::StartupFailure;

pub struct StartupState {
    failure: Option<StartupFailure>,
}

impl StartupState {
    pub fn ok() -> Self {
        Self { failure: None }
    }

    pub fn failed(failure: StartupFailure) -> Self {
        Self {
            failure: Some(failure),
        }
    }
}

#[tauri::command]
pub fn startup_status(state: tauri::State<'_, StartupState>) -> Option<StartupFailure> {
    state.failure.clone()
}
