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
}

export const notesApi = {
  list: (query: string | null, tag: string | null) => invoke<NoteRow[]>("notes_list", { query, tag }),
  create: (kind: "note" | "idea", title: string, body: string, tags: string[]) =>
    invoke<NoteRow>("notes_create", { kind, title, body, tags }),
  update: (id: string, expectedRevision: number, title: string, body: string, tags: string[]) =>
    invoke<NoteRow>("notes_update", { id, expectedRevision, title, body, tags }),
  link: (id: string, targetKind: "strategy" | "player" | "match_map", targetId: string) =>
    invoke<NoteRow>("notes_link", { id, targetKind, targetId }),
  promote: (id: string, map: string, side: "attack" | "defense") =>
    invoke<{ summary: { id: string; name: string } }>("notes_promote", { input: { id, map, side } }),
};
