import { invoke } from "@tauri-apps/api/core";

export type Field =
  | "kills" | "deaths" | "assists" | "roundsPlayed" | "damage" | "combatScore"
  | "kastRounds" | "firstKills" | "firstDeaths" | "kastPercent";

export interface ScoreLine {
  line: number;
  player: string;
  kills: number | null;
  deaths: number | null;
  assists: number | null;
  roundsPlayed: number | null;
  damage: number | null;
  combatScore: number | null;
  kastRounds: number | null;
  firstKills: number | null;
  firstDeaths: number | null;
  kastFraction: number | null;
}

export interface LineProblem {
  line: number;
  column: string | null;
  message: string;
}

export interface Preview {
  delimiter: string;
  headers: string[];
  unmappedHeaders: string[];
  lines: ScoreLine[];
  problems: LineProblem[];
  mappedFields: string[];
}

export type PlayerMatch =
  | { status: "matched"; playerId: string; via: string }
  | { status: "ambiguous"; playerIds: string[] }
  | { status: "unmatched" };

export interface Conflict {
  playerId: string;
  field: string;
  current: string | null;
  incoming: string;
}

export interface CommitReport {
  batchId: string | null;
  alreadyImported: boolean;
  added: number;
  updated: number;
  unchanged: number;
  conflicts: Conflict[];
}

export interface ResolvedLine {
  playerId: string;
  line: ScoreLine;
}

export interface StatView {
  playerId: string;
  player: string;
  kills: number | null;
  deaths: number | null;
  assists: number | null;
  roundsPlayed: number | null;
  damage: number | null;
  combatScore: number | null;
  kastFraction: number | null;
  source: string;
  manual: boolean;
}

export interface BatchRow {
  id: string;
  source: string;
  importedAtMs: number;
}

/** A screenshot read on this PC. Text goes through the same preview as a paste; nothing is saved. */
export interface ScreenshotRead {
  text: string;
  uncertain: { line: number; column: number; text: string; reason: string }[];
  headerNotes: string[];
}

export const scoreboardApi = {
  readScreenshot: () => invoke<ScreenshotRead | null>("scoreboard_read_screenshot"),
  preview: (text: string, overrides: [string, Field | null][] | null) =>
    invoke<Preview>("scoreboard_preview", { text, overrides }),
  template: () => invoke<string>("scoreboard_template"),
  match: (names: string[]) => invoke<PlayerMatch[]>("scoreboard_match", { names }),
  aliasAdd: (alias: string, playerId: string) => invoke<void>("scoreboard_alias_add", { alias, playerId }),
  commit: (mapId: string, lines: ResolvedLine[], acceptReplacingManual: boolean) =>
    invoke<CommitReport>("scoreboard_commit", {
      input: { mapId, source: "paste", lines, acceptReplacingManual },
    }),
  undo: (batchId: string) => invoke<[number, number]>("scoreboard_undo", { batchId }),
  stats: (mapId: string) => invoke<StatView[]>("scoreboard_stats", { mapId }),
  batches: (mapId: string) => invoke<BatchRow[]>("scoreboard_batches", { mapId }),
  totalsCheck: (recorded: [number, number] | null, imported: [number, number] | null) =>
    invoke<string | null>("scoreboard_totals_check", { recorded, imported }),
  /** Removes one player's row for a map. The rest of the map stays. */
  deleteRow: (mapId: string, playerId: string) => invoke<void>("scoreboard_delete_row", { mapId, playerId }),
  /** Clears the whole scoreboard for one map so it can be imported again. */
  clearMap: (mapId: string) => invoke<void>("scoreboard_clear_map", { mapId }),
  saveManual: (mapId: string, playerId: string, line: ScoreLine) =>
    invoke<void>("scoreboard_save_manual", { input: { mapId, playerId, line } }),
  setCompleted: (mapId: string, completed: boolean) => invoke<void>("match_set_completed", { mapId, completed }),
};
