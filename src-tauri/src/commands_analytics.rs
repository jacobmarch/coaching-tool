//! Analytics commands. They return aggregates only: counts, ratios, tag totals and record IDs,
//! never note bodies or raw rows. Every figure carries its denominator so the UI can label it.

use std::collections::BTreeMap;

use coach_core::WireError;
use coach_core::analytics::{
    AnalyticsFilter, Bucket, RateReport, WinLossReport, drill, rate, win_loss, win_loss_by,
};
use serde::Serialize;
use tauri::State;

use crate::worker::DbWorker;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsSummary {
    pub win_loss: WinLossReport,
    pub by_version: BTreeMap<String, WinLossReport>,
    pub by_map: BTreeMap<String, WinLossReport>,
    pub adr: RateReport,
    pub acs: RateReport,
    pub kast: RateReport,
    pub mistake_tag_counts: BTreeMap<String, u32>,
}

#[tauri::command]
pub async fn analytics_summary(
    db: State<'_, DbWorker>,
    filter: AnalyticsFilter,
) -> Result<AnalyticsSummary, WireError> {
    db.run(move |s| {
        let attempts = s.attempt_facts(&filter)?;
        let rates = s.rate_facts(&filter)?;
        let mistake_tag_counts = s.mistake_tag_counts(&filter)?;
        Ok(AnalyticsSummary {
            win_loss: win_loss(&attempts),
            by_version: win_loss_by(&attempts, |a| a.version_id.as_deref()),
            by_map: win_loss_by(&attempts, |a| a.map_name.as_deref()),
            adr: rate(&rates.adr),
            acs: rate(&rates.acs),
            kast: rate(&rates.kast),
            mistake_tag_counts,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

/// Attempt IDs behind one figure, so each rate can be traced to its eligible records.
#[tauri::command]
pub async fn analytics_drill(
    db: State<'_, DbWorker>,
    filter: AnalyticsFilter,
    bucket: Bucket,
) -> Result<Vec<String>, WireError> {
    db.run(move |s| Ok(drill(&s.attempt_facts(&filter)?, bucket)))
        .await
        .map_err(|e| e.to_wire())
}
