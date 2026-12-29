import { invoke } from "@tauri-apps/api/core";

export type AttemptKind = "primary" | "secondary" | "aborted" | "repeat";
export type ExecutionOutcome = "executed" | "partial" | "failed" | "unknown";

export interface AttemptRow {
  id: string;
  versionId: string | null;
  freeLabel: string | null;
  callOrder: number;
  kind: AttemptKind;
  stageReached: string | null;
  executionOutcome: ExecutionOutcome | null;
  objectiveAchieved: boolean | null;
  siteTaken: boolean | null;
  /** The map and round the attempt was made in, when linked. */
  mapId: string | null;
  roundNo: number | null;
}

export interface NewAttempt {
  strategyId: string;
  versionId: string | null;
  freeLabel: string | null;
  mapId: null;
  roundNo: null;
  callOrder: number;
  kind: AttemptKind;
  stageReached: string | null;
  executionOutcome: ExecutionOutcome | null;
  objectiveAchieved: boolean | null;
  siteTaken: boolean | null;
}

export const attemptApi = {
  add: (input: NewAttempt) => invoke<string>("attempt_add", { input }),
  list: (strategyId: string, scope: "version" | "unassigned" | "all", versionId: string | null) =>
    invoke<AttemptRow[]>("attempt_list", { strategyId, scope, versionId }),
  assignVersion: (attemptId: string, versionId: string) => invoke<void>("attempt_assign_version", { attemptId, versionId }),
};
