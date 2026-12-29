// The only search module that talks to Tauri.
import { invoke } from "@tauri-apps/api/core";

export interface SearchHit {
  kind: "strategy" | "player" | "practice" | "session";
  id: string;
  title: string;
  detail: string;
}

export const searchApi = {
  global: (query: string) => invoke<SearchHit[]>("search_global", { query }),
};

export const KIND_LABELS: Record<SearchHit["kind"], string> = {
  strategy: "Strategy",
  player: "Player",
  practice: "Practice",
  session: "Match",
};
