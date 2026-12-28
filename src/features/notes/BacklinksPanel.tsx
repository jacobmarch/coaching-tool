import { useEffect, useState } from "react";
import { notesApi, type Backlink } from "../../services/notesApi";

/** Notes that link to this record. Archived notes are shown and marked, not dropped. */
export function BacklinksPanel({ kind, id }: { kind: "strategy" | "player" | "match_map"; id: string }) {
  const [links, setLinks] = useState<Backlink[]>([]);
  useEffect(() => {
    let live = true;
    void notesApi.backlinks(kind, id).then((l) => live && setLinks(l)).catch(() => live && setLinks([]));
    return () => {
      live = false;
    };
  }, [kind, id]);
  return (
    <section aria-label="Notes linked here" style={{ fontSize: 13 }}>
      <strong>Notes linked here</strong>{" "}
      {links.length === 0 && <span style={{ color: "#a0a7b4" }}>none</span>}
      {links.map((l) => (
        <span key={l.noteId} style={{ marginLeft: 8, color: l.archived ? "#a0a7b4" : undefined }}>
          {l.title}{l.archived ? " (archived)" : ""}
        </span>
      ))}
    </section>
  );
}
