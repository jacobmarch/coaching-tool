import { invoke } from "@tauri-apps/api/core";

export interface VideoRow {
  id: string;
  youtubeId: string;
  title: string;
  revision: number;
  mapCount: number;
  markerCount: number;
  updatedAtMs: number;
}

export interface MapSegment {
  id: string;
  videoId: string;
  mapName: string;
  matchMapId: string | null;
  startMs: number;
}

export interface Marker {
  id: string;
  videoId: string;
  youtubeId: string;
  atMs: number;
  note: string;
  tags: string[];
  strategyId: string | null;
  playerId: string | null;
  revision: number;
  updatedAtMs: number;
}

export interface MarkerInput {
  id?: string | null;
  expectedRevision?: number | null;
  videoId: string;
  atMs: number;
  note: string;
  tags: string[];
  strategyId?: string | null;
  playerId?: string | null;
}

export const filmApi = {
  videos: (query: string | null) => invoke<VideoRow[]>("film_videos_list", { query }),
  addVideo: (youtubeId: string, title: string) =>
    invoke<VideoRow>("film_video_add", { youtubeId, title }),
  renameVideo: (id: string, expectedRevision: number, title: string) =>
    invoke<VideoRow>("film_video_rename", { id, expectedRevision, title }),
  removeVideo: (id: string) => invoke<void>("film_video_remove", { id }),
  segments: (videoId: string) => invoke<MapSegment[]>("film_segments_list", { videoId }),
  addSegment: (videoId: string, mapName: string, startMs: number, matchMapId: string | null) =>
    invoke<MapSegment>("film_segment_add", { videoId, mapName, startMs, matchMapId }),
  removeSegment: (id: string) => invoke<void>("film_segment_remove", { id }),
  markers: (videoId: string) => invoke<Marker[]>("film_markers_list", { videoId }),
  allMarkers: () => invoke<Marker[]>("film_markers_all"),
  markersForPlayer: (playerId: string) => invoke<Marker[]>("film_markers_for_player", { playerId }),
  saveMarker: (input: MarkerInput) => invoke<Marker>("film_marker_save", { input }),
  deleteMarker: (id: string) => invoke<void>("film_marker_delete", { id }),
  markerObservationCount: (markerId: string) => invoke<number>("film_marker_observation_count", { markerId }),
};
