import { invoke } from "@tauri-apps/api/core";

/** A count over a count. `value` is null when the denominator is zero; show an em dash. */
export interface Ratio {
  numerator: number;
  denominator: number;
}

export interface WinLossReport {
  completed: number;
  unfinished: number;
  wins: number;
  losses: number;
  rawWinRate: Ratio;
  flagged: number;
  keptWinRate: Ratio;
  flaggedWins: number;
  flaggedLosses: number;
  friendlyHeroShareOfWins: Ratio;
  executionMistakes: number;
  executionMistakesInLosses: number;
  unreviewed: number;
  objectiveSuccess: Ratio;
}

export interface AdrReport {
  roundsInScope: number;
  roundsWithDamage: number;
  totalDamage: number;
  adr: number | null;
  coverage: Ratio;
  mapsWithoutRounds: number;
  mapsInvalid: number;
}

export interface AnalyticsSummary {
  winLoss: WinLossReport;
  damage: AdrReport;
  mistakeTagCounts: Record<string, number>;
}

/** Filters match the Rust `AnalyticsFilter`. Omit a field to leave it unfiltered. */
export interface AnalyticsFilter {
  strategyId?: string | null;
  /** Set to one version, or leave unset to combine every version. */
  versionId?: string | null;
  mapName?: string | null;
  matchKind?: "official" | "scrim" | "ranked" | "other" | null;
  playedFrom?: string | null;
  playedTo?: string | null;
  lastMaps?: number | null;
  playerId?: string | null;
}

export const analyticsApi = {
  summary: (filter: AnalyticsFilter) =>
    invoke<AnalyticsSummary>("analytics_summary", { filter }),
};

/** Value of a ratio, or null when nothing was eligible. */
export function ratioValue(r: Ratio): number | null {
  return r.denominator > 0 ? r.numerator / r.denominator : null;
}
