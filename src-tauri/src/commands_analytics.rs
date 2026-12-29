//! Analytics command. It returns aggregates only: counts, ratios and tag totals, never note
//! bodies or raw rows. Every figure carries its denominator so the UI can label it.

use std::collections::BTreeMap;

use coach_core::WireError;
use coach_core::analytics::{AdrReport, AnalyticsFilter, WinLossReport, adr, win_loss};
use serde::Serialize;
use tauri::State;

use crate::worker::DbWorker;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    pub win_loss: WinLossReport,
    pub damage: AdrReport,
    pub mistake_tag_counts: BTreeMap<String, u32>,
}

#[tauri::command]
pub async fn analytics_summary(
    db: State<'_, DbWorker>,
    filter: AnalyticsFilter,
) -> Result<AnalyticsSummary, WireError> {
    db.run(move |s| {
        let attempts = s.attempt_facts(&filter)?;
        let damage = s.damage_facts(&filter)?;
        let mistake_tag_counts = s.mistake_tag_counts(&filter)?;
        Ok(AnalyticsSummary {
            win_loss: win_loss(&attempts),
            damage: adr(&damage),
            mistake_tag_counts,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}
