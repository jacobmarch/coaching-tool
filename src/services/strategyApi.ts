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

export interface AssetInfo {
  id: string;
  strategyId: string;
  sha256: string;
  bytes: number;
  width: number;
  height: number;
  displayName: string;
  createdAtMs: number;
}

export const strategyApi = {
  images: (id: string) => invoke<AssetInfo[]>("strategy_images", { id }),
  attachImage: (id: string) => invoke<AssetInfo | null>("strategy_attach_image", { id }),
  imageData: (id: string, sha256: string) => invoke<string>("strategy_image_data", { id, sha256 }),
  list: (limit?: number) => invoke<StrategySummary[]>("strategy_list", { limit: limit ?? null }),
  get: (id: string) => invoke<Strategy>("strategy_get", { id }),
  create: (draft: StrategyDraft) => invoke<Strategy>("strategy_create", { draft }),
  duplicate: (id: string) => invoke<Strategy>("strategy_duplicate", { id }),
  publish: (id: string, expectedRevision: number, label: string) =>
    invoke<{ id: string; versionNo: number; label: string; publishedAtMs: number }>("strategy_publish", { id, expectedRevision, label }),
  versions: (id: string) =>
    invoke<{ id: string; versionNo: number; label: string; publishedAtMs: number }[]>("strategy_versions", { id }),
  restoreVersion: (id: string, versionId: string, expectedRevision: number) =>
    invoke<Strategy>("strategy_restore_version", { id, versionId, expectedRevision }),
  versionParts: (versionId: string) =>
    invoke<{ compositionName: string | null; compositionRecorded: boolean; calibrationRecorded: boolean; abilityCount: number | null; boardRecorded: boolean }>(
      "strategy_version_parts",
      { versionId },
    ),
  setComposition: (id: string, expectedRevision: number, compositionId: string | null) =>
    invoke<number>("strategy_set_composition", { id, expectedRevision, compositionId }),
  saveDraft: (id: string, expectedRevision: number, draft: StrategyDraft) =>
    invoke<Strategy>("strategy_save_draft", { id, expectedRevision, draft }),
};
