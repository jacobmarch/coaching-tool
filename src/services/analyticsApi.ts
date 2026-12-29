import { invoke } from "@tauri-apps/api/core";

/** A count over a count. `value` is null when nothing was eligible: show an em dash. */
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

/** A per-round rate such as ADR, ACS or KAST. `estimated` means a source-reported rate was used. */
export interface RateReport {
  roundsInScope: number;
  roundsWithValue: number;
  total: number;
  value: number | null;
  coverage: Ratio;
  estimated: boolean;
  reportedMaps: number;
  mapsWithoutRounds: number;
  mapsInvalid: number;
  discrepancyMaps: number;
}

export interface AnalyticsSummary {
  winLoss: WinLossReport;
  byVersion: Record<string, WinLossReport>;
  byMap: Record<string, WinLossReport>;
  adr: RateReport;
  acs: RateReport;
  kast: RateReport;
  mistakeTagCounts: Record<string, number>;
}

export type Bucket =
  | "rawWins"
  | "rawLosses"
  | "flagged"
  | "kept"
  | "friendlyHeroWins"
  | "executionMistakes"
  | "unfinished";

/** Filters match the Rust `AnalyticsFilter`. Omit a field to leave it unfiltered. */
export interface AnalyticsFilter {
  strategyId?: string | null;
  versionId?: string | null;
  mapName?: string | null;
  matchKind?: "official" | "scrim" | "ranked" | "other" | null;
  playedFrom?: string | null;
  playedTo?: string | null;
  lastMaps?: number | null;
  playerId?: string | null;
}

export const analyticsApi = {
  summary: (filter: AnalyticsFilter) => invoke<AnalyticsSummary>("analytics_summary", { filter }),
  drill: (filter: AnalyticsFilter, bucket: Bucket) => invoke<string[]>("analytics_drill", { filter, bucket }),
};

/** Value of a ratio, or null when nothing was eligible. */
export function ratioValue(r: Ratio): number | null {
  return r.denominator > 0 ? r.numerator / r.denominator : null;
}

/** Shows a ratio as "62.5% (5 of 8)", or an em dash when undefined. */
export function formatRatio(r: Ratio): string {
  const v = ratioValue(r);
  if (v === null) return `— (0 of ${r.denominator})`;
  return `${(v * 100).toFixed(1)}% (${r.numerator} of ${r.denominator})`;
}

/** Shows a per-round rate, or an em dash when undefined. */
export function formatRate(r: RateReport, digits = 1): string {
  if (r.value === null) return `— (coverage ${r.coverage.numerator} of ${r.coverage.denominator} rounds)`;
  return `${r.value.toFixed(digits)}${r.estimated ? " (estimated)" : ""}`;
}
