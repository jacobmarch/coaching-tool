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

export interface MapReply {
  state: MapState;
  newestSeq: number | null;
  revisions: [number, number][];
  /** Round number, side, reason and revision. Side and reason are null until recorded. */
  details: [number, string | null, string | null, number][];
}

export interface SessionRow {
  id: string;
  name: string;
  opponent: string;
  kind: SessionKind;
  playedOn: string;
  maps: [string, number, string][];
}

export const matchApi = {
  listSessions: () => invoke<SessionRow[]>("match_list_sessions"),
  createSession: (input: { name: string; opponent: string; kind: SessionKind; playedOn: string }) =>
    invoke<string>("match_create_session", { input }),
  addMap: (sessionId: string, mapName: string) => invoke<string>("match_add_map", { sessionId, mapName }),
  /** Corrects the overtime flag against the map's overtimeRevision. Returns the new revision. */
  setOvertime: (mapId: string, overtime: boolean, expectedRevision: number) =>
    invoke<number>("match_set_overtime", { mapId, overtime, expectedRevision }),
  mapState: (mapId: string) => invoke<MapReply>("match_map_state", { mapId }),
  recordRound: (mapId: string, opId: string, roundNo: number, outcome: Outcome) =>
    invoke<MapReply>("match_record_round", { mapId, opId, roundNo, outcome }),
  correctRound: (mapId: string, opId: string, roundNo: number, outcome: Outcome, expectedRevision: number) =>
    invoke<MapReply>("match_correct_round", { mapId, opId, roundNo, outcome, expectedRevision }),
  /** Side and outcome reason. Pass null to leave a field unrecorded. */
  setRoundDetail: (
    mapId: string,
    roundNo: number,
    expectedRevision: number,
    side: "attack" | "defense" | null,
    reason: string | null,
  ) =>
    invoke<{ side: string | null; reason: string | null; revision: number }>("match_set_round_detail", {
      mapId,
      roundNo,
      expectedRevision,
      side,
      reason,
    }),
  undo: (mapId: string, seq: number) => invoke<MapReply>("match_undo", { mapId, seq }),
};

/** One ID per submission. A double press reuses nothing: each new click gets its own ID, and a
 * retry of the same click reuses its ID so the backend can ignore the duplicate. */
export function newOpId(): string {
  const c = globalThis.crypto;
  if (c && "randomUUID" in c) return `op-${c.randomUUID()}`;
  return `op-${Date.now()}-${Math.random().toString(36).slice(2, 12)}`;
}
