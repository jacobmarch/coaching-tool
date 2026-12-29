import { invoke } from "@tauri-apps/api/core";
import type { MapSplit, RateReport } from "./analyticsApi";
import type { ObservationRow } from "./observationApi";

export interface Rating {
  criterion: string;
  score: number;
}

export interface AssessmentRow {
  id: string;
  playerId: string;
  rubricVersion: string;
  role: string;
  ratings: Rating[];
  rationale: string;
  reviewOn: string;
  observationIds: string[];
  createdAtMs: number;
}

export interface AssessmentInput {
  role: string;
  ratings: Rating[];
  rationale: string;
  reviewOn: string;
  observationIds: string[];
}

export interface ObjectiveEvent {
  status: string;
  note: string;
  atMs: number;
}

export interface ObjectiveRow {
  id: string;
  playerId: string;
  title: string;
  baseline: string;
  target: string;
  measure: string;
  dueOn: string | null;
  drill: string;
  status: "active" | "completed" | "reopened";
  markerIds: string[];
  history: ObjectiveEvent[];
  revision: number;
}

export interface ObjectiveInput {
  title: string;
  baseline: string;
  target: string;
  measure: string;
  dueOn: string | null;
  drill: string;
}

export interface PlayerProfile {
  adr: RateReport;
  acs: RateReport;
  kast: RateReport;
  mapSplits: MapSplit[];
  observations: ObservationRow[];
  assessments: AssessmentRow[];
  objectives: ObjectiveRow[];
}

export interface RubricInfo {
  version: string;
  anchors: string[];
  roles: { role: string; criteria: string[] }[];
}

export const developmentApi = {
  rubric: () => invoke<RubricInfo>("rubric_info"),
  profile: (playerId: string) => invoke<PlayerProfile>("player_profile", { playerId }),
  createAssessment: (playerId: string, input: AssessmentInput) =>
    invoke<AssessmentRow>("assessment_create", { playerId, input }),
  createObjective: (playerId: string, input: ObjectiveInput) =>
    invoke<ObjectiveRow>("objective_create", { playerId, input }),
  updateObjective: (id: string, expectedRevision: number, input: ObjectiveInput) =>
    invoke<ObjectiveRow>("objective_update", { id, expectedRevision, input }),
  setObjectiveStatus: (id: string, expectedRevision: number, status: string, note: string) =>
    invoke<ObjectiveRow>("objective_status", { id, expectedRevision, status, note }),
  linkObjectiveClip: (id: string, markerId: string) => invoke<ObjectiveRow>("objective_link_clip", { id, markerId }),
};
