import { invoke } from "@tauri-apps/api/core";

export type Outcome = "win" | "loss";
export type SessionKind = "official" | "scrim" | "ranked" | "other";

export interface MapState {
  mapId: string;
  mapNo: number;
  mapName: string;
  overtime: boolean;
  overtimeRevision: number;
  completed: boolean;
  wins: number;
  losses: number;
  nextRound: number;
  rounds: [number, Outcome][];
  canUndo: boolean;
}

export const MISTAKE_TAGS = [
  "missed_angle", "missed_utility", "mistiming", "failed_trade", "unsupported_entry", "poor_spacing",
  "overextension", "communication", "positioning", "rotation", "target_selection", "incorrect_read",
  "design_flaw", "opponent_adjustment",
] as const;

export interface RoundDetail {
  roundNo: number;
  side: "attack" | "defense" | null;
  reason: string | null;
  economyOurs: string | null;
  economyTheirs: string | null;
  plant: string | null;
  defuse: string | null;
  mistakeTags: string[];
  note: string | null;
  revision: number;
  openingDuel: string | null;
  communication: string | null;
  execution: string | null;
  heroOurs: string | null;
  heroTheirs: string | null;
}

export interface RoundDetailInput {
  side: "attack" | "defense" | null;
  reason: string | null;
  economyOurs: string | null;
  economyTheirs: string | null;
  plant: string | null;
  defuse: string | null;
  mistakeTags: string[];
  note: string | null;
  openingDuel: string | null;
  communication: string | null;
  execution: string | null;
  heroOurs: string | null;
  heroTheirs: string | null;
}

export interface MapReply {
  state: MapState;
  newestSeq: number | null;
  revisions: [number, number][];
  /** Optional round detail. Every field is null or empty until recorded. */
  details: RoundDetail[];
}

export interface SessionRow {
  id: string;
  name: string;
  opponent: string;
  kind: SessionKind;
  playedOn: string;
  maps: [string, number, string][];
  /** Rounds won and lost across the session's maps. */
  roundsWon: number;
  roundsLost: number;
}

export interface SessionImpact {
  maps: number;
  rounds: number;
  scoreboardRows: number;
  attempts: number;
  filmLinks: number;
}

export interface MapImpact {
  rounds: number;
  scoreboardRows: number;
  attempts: number;
}

export const matchApi = {
  listSessions: () => invoke<SessionRow[]>("match_list_sessions"),
  createSession: (input: { name: string; opponent: string; kind: SessionKind; playedOn: string }) =>
    invoke<string>("match_create_session", { input }),
  updateSession: (input: { sessionId: string; name: string; opponent: string; kind: SessionKind; playedOn: string }) =>
    invoke<void>("match_update_session", { input }),
  sessionImpact: (sessionId: string) => invoke<SessionImpact>("match_session_impact", { sessionId }),
  deleteSession: (sessionId: string) => invoke<void>("match_delete_session", { sessionId }),
  addMap: (sessionId: string, mapName: string) => invoke<string>("match_add_map", { sessionId, mapName }),
  updateMap: (mapId: string, mapName: string) => invoke<void>("match_update_map", { mapId, mapName }),
  mapImpact: (mapId: string) => invoke<MapImpact>("match_map_impact", { mapId }),
  deleteMap: (mapId: string) => invoke<void>("match_delete_map", { mapId }),
  /** Corrects the overtime flag against the map's overtimeRevision. Returns the new revision. */
  setOvertime: (mapId: string, overtime: boolean, expectedRevision: number) =>
    invoke<number>("match_set_overtime", { mapId, overtime, expectedRevision }),
  mapState: (mapId: string) => invoke<MapReply>("match_map_state", { mapId }),
  recordRound: (mapId: string, opId: string, roundNo: number, outcome: Outcome) =>
    invoke<MapReply>("match_record_round", { mapId, opId, roundNo, outcome }),
  correctRound: (mapId: string, opId: string, roundNo: number, outcome: Outcome, expectedRevision: number) =>
    invoke<MapReply>("match_correct_round", { mapId, opId, roundNo, outcome, expectedRevision }),
  /** Corrects one round's optional detail against its revision. Unrecorded fields are null. */
  setRoundDetail: (mapId: string, roundNo: number, expectedRevision: number, input: RoundDetailInput) =>
    invoke<RoundDetail>("match_set_round_detail", { mapId, roundNo, expectedRevision, input }),
  undo: (mapId: string, seq: number) => invoke<MapReply>("match_undo", { mapId, seq }),
};

/** One ID per submission. A double press reuses nothing: each new click gets its own ID, and a
 * retry of the same click reuses its ID so the backend can ignore the duplicate. */
export function newOpId(): string {
  const c = globalThis.crypto;
  if (c && "randomUUID" in c) return `op-${c.randomUUID()}`;
  return `op-${Date.now()}-${Math.random().toString(36).slice(2, 12)}`;
}
