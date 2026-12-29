import { invoke } from "@tauri-apps/api/core";
import type { Marker } from "./filmApi";

export type ObservationCategory =
  | "strategy_design"
  | "execution"
  | "communication"
  | "utility"
  | "spacing_trades"
  | "individual_mistake"
  | "opponent_adaptation"
  | "exceptional_play";

export type Rating = "good" | "mixed" | "poor" | "unknown";

export interface QualityInput {
  axis: "design" | "execution";
  rating: Rating;
  rationale: string;
}

export interface ObservationInput {
  title: string;
  category: ObservationCategory;
  detail: string;
  executionStage: string | null;
  followUp: string;
  playerIds: string[];
  tags: string[];
  heroOurs: "yes" | "no" | "unknown" | null;
  heroTheirs: "yes" | "no" | "unknown" | null;
  attemptIds: string[];
  markerIds: string[];
  quality: QualityInput[];
}

export interface ObservationRow extends ObservationInput {
  id: string;
  revision: number;
  updatedAtMs: number;
  needsReview: boolean;
  reconciledAtMs: number | null;
}

export const DEFAULT_TAGS = [
  "missed-angle", "missed-utility", "mistiming", "failed-trade", "unsupported-entry", "poor-spacing",
  "overextension", "communication", "positioning", "rotation", "target-selection", "incorrect-read",
  "design-flaw", "opponent-adjustment",
] as const;

export const CATEGORY_LABELS: Record<ObservationCategory, string> = {
  strategy_design: "Strategy design",
  execution: "Execution",
  communication: "Communication",
  utility: "Utility",
  spacing_trades: "Spacing and trades",
  individual_mistake: "Individual mistake",
  opponent_adaptation: "Opponent adaptation",
  exceptional_play: "Exceptional play",
};

export const reconciliationApi = {
  needingReview: () => invoke<ObservationRow[]>("observation_needing_review"),
  reconcile: (id: string, expectedRevision: number) =>
    invoke<ObservationRow>("observation_reconcile", { id, expectedRevision }),
};

export const observationApi = {
  create: (input: ObservationInput) => invoke<ObservationRow>("observation_create", { input }),
  update: (id: string, expectedRevision: number, input: ObservationInput) =>
    invoke<ObservationRow>("observation_update", { id, expectedRevision, input }),
  get: (id: string) => invoke<ObservationRow>("observation_get", { id }),
  byTag: (tag: string) => invoke<ObservationRow[]>("observation_by_tag", { tag }),
  clipsForAttempt: (attemptId: string) => invoke<Marker[]>("attempt_clips", { attemptId }),
  attemptsForClip: (markerId: string) => invoke<string[]>("clip_attempts", { markerId }),
};
