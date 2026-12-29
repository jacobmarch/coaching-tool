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

/** One player's own rates over the scope. Each rate keeps its coverage. */
export interface PlayerRates {
  playerId: string;
  displayName: string;
  adr: RateReport;
  acs: RateReport;
  kast: RateReport;
}

/** A player's rates on one map name. Several recorded maps with the same name are one split. */
export interface MapSplit {
  mapName: string;
  adr: RateReport;
  acs: RateReport;
  kast: RateReport;
}

export interface AnalyticsSummary {
  winLoss: WinLossReport;
  byVersion: Record<string, WinLossReport>;
  byMap: Record<string, WinLossReport>;
  byTeam: Record<string, WinLossReport>;
  byComposition: Record<string, WinLossReport>;
  teamLabels: Record<string, string>;
  compositionLabels: Record<string, string>;
  byPlayer: PlayerRates[];
  adr: RateReport;
  acs: RateReport;
  kast: RateReport;
  mistakeTagCounts: Record<string, number>;
}

export type Dimension = "version" | "map" | "team" | "composition";

/** A dashboard row. `key` is the stored ID, the map name, or "" for an unknown value. */
export interface GroupRef {
  dimension: Dimension;
  key: string;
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
  drill: (filter: AnalyticsFilter, bucket: Bucket, group?: GroupRef) =>
    invoke<string[]>("analytics_drill", { filter, bucket, group: group ?? null }),
  rateRecords: (filter: AnalyticsFilter) => invoke<string[]>("analytics_rate_records", { filter }),
};

/** The label for a group key, or the key itself when no name was recorded. An empty key is unknown. */
export function groupLabel(key: string, labels: Record<string, string>, unknown: string): string {
  if (key === "") return unknown;
  return labels[key] ?? key;
}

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
