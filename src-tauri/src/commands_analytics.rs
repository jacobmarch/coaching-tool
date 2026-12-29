//! Analytics commands. They return aggregates only: counts, ratios, tag totals and record IDs,
//! never note bodies or raw rows. Every figure carries its denominator so the UI can label it.

use std::collections::BTreeMap;

use coach_core::WireError;
use coach_core::analytics::{
    AnalyticsFilter, Bucket, GroupRef, PlayerRates, RateReport, WinLossReport, drill, drill_group,
    rate, win_loss, win_loss_by,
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
    pub by_team: BTreeMap<String, WinLossReport>,
    pub by_composition: BTreeMap<String, WinLossReport>,
    /// Display names for the team and composition keys. A key with no name is shown by its ID.
    pub team_labels: BTreeMap<String, String>,
    pub composition_labels: BTreeMap<String, String>,
    pub by_player: Vec<PlayerRates>,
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
        let mut team_labels = BTreeMap::new();
        let mut composition_labels = BTreeMap::new();
        for a in &attempts {
            if let (Some(id), Some(name)) = (&a.team_id, &a.team_name) {
                team_labels
                    .entry(id.clone())
                    .or_insert_with(|| name.clone());
            }
            if let (Some(id), Some(name)) = (&a.composition_id, &a.composition_name) {
                composition_labels
                    .entry(id.clone())
                    .or_insert_with(|| name.clone());
            }
        }
        Ok(AnalyticsSummary {
            win_loss: win_loss(&attempts),
            by_version: win_loss_by(&attempts, |a| a.version_id.as_deref()),
            by_map: win_loss_by(&attempts, |a| a.map_name.as_deref()),
            by_team: win_loss_by(&attempts, |a| a.team_id.as_deref()),
            by_composition: win_loss_by(&attempts, |a| a.composition_id.as_deref()),
            team_labels,
            composition_labels,
            by_player: s.player_rates(&filter)?,
            adr: rate(&rates.adr),
            acs: rate(&rates.acs),
            kast: rate(&rates.kast),
            mistake_tag_counts,
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

/// Attempt IDs behind one figure, so each rate can be traced to its eligible records. With a
/// group, only the attempts in that group are listed.
#[tauri::command]
pub async fn analytics_drill(
    db: State<'_, DbWorker>,
    filter: AnalyticsFilter,
    bucket: Bucket,
    group: Option<GroupRef>,
) -> Result<Vec<String>, WireError> {
    db.run(move |s| {
        let attempts = s.attempt_facts(&filter)?;
        Ok(match group {
            Some(g) => drill_group(&attempts, &g, bucket),
            None => drill(&attempts, bucket),
        })
    })
    .await
    .map_err(|e| e.to_wire())
}

/// The `mapId:playerId` stat rows behind the per-round rates in the scope.
#[tauri::command]
pub async fn analytics_rate_records(
    db: State<'_, DbWorker>,
    filter: AnalyticsFilter,
) -> Result<Vec<String>, WireError> {
    db.run(move |s| s.rate_record_ids(&filter))
        .await
        .map_err(|e| e.to_wire())
}
