// The only practice module that talks to Tauri. Components never call `invoke` directly.
import { invoke } from "@tauri-apps/api/core";

export interface PlanSummary {
  id: string;
  title: string;
  isTemplate: boolean;
  playedOn: string | null;
  status: string;
  totalMinutes: number;
  activityCount: number;
}

export interface ActivityRow {
  id: string;
  position: number;
  title: string;
  durationMin: number;
  kind: string;
  strategyId: string | null;
  markerId: string | null;
  note: string;
  done: boolean;
  playerIds: string[];
}

export interface ActivityInput {
  title: string;
  durationMin: number;
  kind: string;
  strategyId: string | null;
  markerId: string | null;
  note: string;
  playerIds: string[];
  done: boolean;
}

export interface Attendance {
  playerId: string;
  status: string;
}

export interface FollowUp {
  id: string;
  text: string;
  done: boolean;
  createdAtMs: number;
}

export interface PlanEvent {
  status: string;
  atMs: number;
}

export interface PlanDetail {
  id: string;
  title: string;
  isTemplate: boolean;
  playedOn: string | null;
  teamId: string | null;
  status: string;
  debrief: string;
  revision: number;
  totalMinutes: number;
  activities: ActivityRow[];
  attendance: Attendance[];
  objectiveIds: string[];
  followups: FollowUp[];
  events: PlanEvent[];
}

export interface PlanInput {
  title: string;
  playedOn: string | null;
  teamId: string | null;
  isTemplate: boolean;
}

export interface DueGoal {
  objectiveId: string;
  playerId: string;
  playerName: string;
  title: string;
  dueOn: string;
}

export interface RepeatedTag {
  tag: string;
  attemptIds: string[];
}

export interface PracticeSuggestions {
  dueGoals: DueGoal[];
  repeatedTags: RepeatedTag[];
}

export const practiceApi = {
  list: () => invoke<PlanSummary[]>("practice_list"),
  get: (id: string) => invoke<PlanDetail>("practice_get", { id }),
  create: (input: PlanInput) => invoke<PlanDetail>("practice_create", { input }),
  fromTemplate: (templateId: string, playedOn: string) =>
    invoke<PlanDetail>("practice_from_template", { templateId, playedOn }),
  save: (id: string, expectedRevision: number, input: PlanInput) =>
    invoke<PlanDetail>("practice_save", { id, expectedRevision, input }),
  saveActivities: (id: string, expectedRevision: number, items: ActivityInput[]) =>
    invoke<PlanDetail>("practice_save_activities", { id, expectedRevision, items }),
  setAttendance: (id: string, expectedRevision: number, rows: Attendance[]) =>
    invoke<PlanDetail>("practice_set_attendance", { id, expectedRevision, rows }),
  setObjectives: (id: string, expectedRevision: number, objectiveIds: string[]) =>
    invoke<PlanDetail>("practice_set_objectives", { id, expectedRevision, objectiveIds }),
  setStatus: (id: string, expectedRevision: number, status: string, debrief: string) =>
    invoke<PlanDetail>("practice_set_status", { id, expectedRevision, status, debrief }),
  addFollowup: (planId: string, text: string) => invoke<FollowUp>("practice_add_followup", { planId, text }),
  setFollowupDone: (id: string, done: boolean) => invoke<void>("practice_set_followup_done", { id, done }),
  suggestions: (onOrBefore: string) => invoke<PracticeSuggestions>("practice_suggestions", { onOrBefore }),
};
