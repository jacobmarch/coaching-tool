// The only search module that talks to Tauri.
import { invoke } from "@tauri-apps/api/core";

export interface SearchHit {
  kind: "strategy" | "player" | "practice" | "session" | "note" | "observation";
  id: string;
  title: string;
  detail: string;
  scope: string;
}

export type SearchScope = { scope: "all" } | { scope: "personal" } | { scope: "team"; teamId: string };

export const searchApi = {
  global: (query: string, scope: SearchScope) =>
    invoke<SearchHit[]>("search_global", {
      query,
      scope: scope.scope,
      teamId: scope.scope === "team" ? scope.teamId : null,
    }),
};

export const KIND_LABELS: Record<SearchHit["kind"], string> = {
  strategy: "Strategy",
  player: "Player",
  practice: "Practice",
  session: "Match",
  note: "Note",
  observation: "Observation",
};
