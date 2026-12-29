import { invoke } from "@tauri-apps/api/core";

export interface NoteRow {
  id: string;
  kind: "note" | "idea";
  title: string;
  body: string;
  tags: string[];
  /** [target kind, target id] pairs. */
  links: [string, string][];
  revision: number;
  promotedStrategyId: string | null;
  updatedAtMs: number;
  archived: boolean;
}

export interface Backlink {
  noteId: string;
  title: string;
  archived: boolean;
}

export const notesApi = {
  list: (query: string | null, tag: string | null, includeArchived = false, limit?: number, offset = 0) =>
    invoke<NoteRow[]>("notes_list", { query, tag, includeArchived, limit: limit ?? null, offset }),
  archive: (id: string) => invoke<NoteRow>("notes_archive", { id }),
  restore: (id: string) => invoke<NoteRow>("notes_restore", { id }),
  backlinks: (targetKind: "strategy" | "player" | "match_map", targetId: string) =>
    invoke<Backlink[]>("notes_backlinks", { targetKind, targetId }),
  create: (kind: "note" | "idea", title: string, body: string, tags: string[]) =>
    invoke<NoteRow>("notes_create", { kind, title, body, tags }),
  update: (id: string, expectedRevision: number, title: string, body: string, tags: string[]) =>
    invoke<NoteRow>("notes_update", { id, expectedRevision, title, body, tags }),
  link: (id: string, targetKind: "strategy" | "player" | "match_map", targetId: string) =>
    invoke<NoteRow>("notes_link", { id, targetKind, targetId }),
  promote: (id: string, map: string, side: "attack" | "defense") =>
    invoke<{ id: string; name: string }>("notes_promote", { input: { id, map, side } }),
};
