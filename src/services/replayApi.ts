// The only place the replay import screen calls Tauri for replay files and saved playback.
import { invoke } from "@tauri-apps/api/core";
import type { ReplayPreview } from "../features/replay/model";

export type ReplayTeam = "A" | "B";

/** The replay data kept with a match. Players are sent separately. */
export type ReplayPayload = Omit<ReplayPreview, "players" | "mapName">;

export interface SavedReplayPlayer {
  characterGuid: number;
  name: string | null;
  agent: string | null;
  team: ReplayTeam | null;
}

export interface SavedReplay {
  mapId: string;
  data: ReplayPayload;
  players: SavedReplayPlayer[];
}

export interface ReplayListRow {
  mapId: string;
  sessionName: string;
  opponent: string;
  playedOn: string;
  mapName: string;
  sourceName: string;
}

export const replayApi = {
  pickFile: () => invoke<string | null>("replay_pick_file"),
  preview: (path: string) => invoke<ReplayPreview>("replay_preview", { path }),
  save: (mapId: string, input: { data: ReplayPayload; players: SavedReplayPlayer[] }) =>
    invoke<void>("replay_save", { mapId, input }),
  load: (mapId: string) => invoke<SavedReplay | null>("replay_load", { mapId }),
  list: () => invoke<ReplayListRow[]>("replay_list"),
};
