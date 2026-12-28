// The only module that talks to Tauri. Components never call `invoke` directly.
import { invoke } from "@tauri-apps/api/core";
import type { Strategy, StrategyDraft, StrategySummary, WireError } from "../contracts/types";

export function isWireError(value: unknown): value is WireError {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as WireError).code === "string" &&
    typeof (value as WireError).message === "string"
  );
}

export const strategyApi = {
  list: (limit?: number) => invoke<StrategySummary[]>("strategy_list", { limit: limit ?? null }),
  get: (id: string) => invoke<Strategy>("strategy_get", { id }),
  create: (draft: StrategyDraft) => invoke<Strategy>("strategy_create", { draft }),
  saveDraft: (id: string, expectedRevision: number, draft: StrategyDraft) =>
    invoke<Strategy>("strategy_save_draft", { id, expectedRevision, draft }),
};
