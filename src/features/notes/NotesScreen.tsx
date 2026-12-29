import { useEffect, useState } from "react";
import { notesApi, type NoteRow } from "../../services/notesApi";
import { parseMarkdown, type Block, type Inline } from "./markdown";
import { EmptyState, RecordLink } from "../../ui/blocks";
import { Dialog } from "../../ui/dialog";
import { Select } from "../../ui/controls";
import { Button } from "../../ui/Button";

/** An opponent note with the sections the brief asks for. Plain text, filled in by the coach. */
export const OPPONENT_TEMPLATE = `# Opponent

Team alias:

## Map tendencies

## Compositions

## Counterplay

## Past meetings

## Evidence
`;

function renderInline(i: Inline, key: number) {
  if (i.kind === "bold") return <strong key={key}>{i.text}</strong>;
  if (i.kind === "italic") return <em key={key}>{i.text}</em>;
  if (i.kind === "code") return <code key={key}>{i.text}</code>;
  return <span key={key}>{i.text}</span>;
}

function renderBlock(b: Block, key: number) {
  if (b.kind === "heading") {
    const Tag = b.level === 1 ? "h2" : b.level === 2 ? "h3" : "h4";
    return <Tag key={key} style={{ margin: "8px 0 4px", fontSize: 15 }}>{b.inlines.map(renderInline)}</Tag>;
  }
  if (b.kind === "list") {
    return (
      <ul key={key} style={{ margin: "4px 0", paddingLeft: 20 }}>
        {b.items.map((item, i) => <li key={i}>{item.map(renderInline)}</li>)}
      </ul>
    );
  }
  return <p key={key} style={{ margin: "4px 0" }}>{b.inlines.map(renderInline)}</p>;
}

const NOTE_PAGE = 100;
const splitTags = (raw: string) => raw.split(",").map((t) => t.trim()).filter(Boolean);

function errText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return "That did not save. Nothing changed.";
}

/**
 * Notes and ideas. Bodies are plain text, shown as text, never rendered as HTML. Edits are checked
 * against the note's revision. An idea can be promoted to a strategy, and the note stays as its source.
 */
export function NotesScreen({
  initialNoteId,
  onSelectNote,
  onOpenStrategy,
  onOpenPlayer,
  onOpenMatchMap,
}: {
  /** The note open when the coach last left this screen, so Back restores it. */
  initialNoteId?: string | null;
  onSelectNote?: ((noteId: string) => void) | undefined;
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  onOpenPlayer?: ((playerId: string) => void) | undefined;
  onOpenMatchMap?: ((mapId: string) => void) | undefined;
} = {}) {
  const [notes, setNotes] = useState<NoteRow[]>([]);
  const [query, setQuery] = useState("");
  const [tag, setTag] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState({ kind: "note" as "note" | "idea", title: "", body: "", tags: "" });
  const [creatingNote, setCreatingNote] = useState(false);
  const [linkKind, setLinkKind] = useState<"strategy" | "player" | "match_map">("strategy");
  const [linkId, setLinkId] = useState("");
  const [promoteMap, setPromoteMap] = useState("");
  const [promoteSide, setPromoteSide] = useState<"attack" | "defense">("attack");
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [edit, setEdit] = useState({ title: "", body: "", tags: "" });
  const [showArchived, setShowArchived] = useState(false);

  // The list is loaded in pages. Search and tag filters run in the database, so each page is
  // taken from every matching note.
  const [pageSize, setPageSize] = useState(NOTE_PAGE);
  const loadPage = async (size: number) => {
    try {
      setNotes(await notesApi.list(query || null, tag || null, showArchived, size));
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  useEffect(() => {
    setPageSize(NOTE_PAGE);
    void loadPage(NOTE_PAGE);
    // Reload when the search or tag filter changes.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, tag, showArchived]);

  const load = () => loadPage(pageSize);
  const hasMore = notes.length >= pageSize;
  const showMore = () => {
    const next = pageSize + NOTE_PAGE;
    setPageSize(next);
    void loadPage(next);
  };

  const selected = notes.find((n) => n.id === selectedId) ?? null;

  const choose = (n: NoteRow) => {
    setSelectedId(n.id);
    onSelectNote?.(n.id);
    setEdit({ title: n.title, body: n.body, tags: n.tags.join(", ") });
    setMessage(null);
    setError(null);
  };

  // Restore the note the coach had open before following a link away and back.
  useEffect(() => {
    if (!initialNoteId || selectedId) return;
    const n = notes.find((x) => x.id === initialNoteId);
    if (n) choose(n);
    else if (hasMore) showMore();
    // choose only reads the notes list and sets local state, so it is safe to leave out of the dependencies.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [notes]);

  const create = async () => {
    setError(null);
    try {
      const n = await notesApi.create(draft.kind, draft.title, draft.body, splitTags(draft.tags));
      setDraft({ kind: "note", title: "", body: "", tags: "" });
      setMessage("Saved.");
      await load();
      choose(n);
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const save = async () => {
    if (!selected) return;
    setError(null);
    try {
      const n = await notesApi.update(selected.id, selected.revision, edit.title, edit.body, splitTags(edit.tags));
      setMessage("Saved.");
      await load();
      choose(n);
    } catch (e: unknown) {
      setError(errText(e));
      await load();
    }
  };

  const archiveToggle = async () => {
    if (!selected) return;
    setError(null);
    try {
      const n = selected.archived ? await notesApi.restore(selected.id) : await notesApi.archive(selected.id);
      setMessage(n.archived ? "Archived. Its links are kept and come back on restore." : "Restored with its links.");
      await load();
      choose(n);
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const link = async () => {
    if (!selected || !linkId.trim()) return;
    setError(null);
    try {
      await notesApi.link(selected.id, linkKind, linkId.trim());
      setLinkId("");
      setMessage("Linked.");
      await load();
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const promote = async () => {
    if (!selected) return;
    setError(null);
    try {
      const s = await notesApi.promote(selected.id, promoteMap.trim(), promoteSide);
      setMessage(`Promoted to strategy "${s.name}". This note stays as its source.`);
      await load();
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  return (
    <section aria-label="Notes" style={{ display: "flex", gap: 16, alignItems: "flex-start" }}>
      <div style={{ display: "flex", flexDirection: "column", gap: 10, width: 320 }}>
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
          <h1 style={{ fontSize: 18, margin: 0 }}>Notes and ideas</h1>
          <Button variant="primary" onClick={() => setCreatingNote(true)}>New note</Button>
        </div>
        <input aria-label="Search notes" placeholder="Search title or text" value={query} onChange={(e) => setQuery(e.target.value)} />
        <input aria-label="Filter by tag" placeholder="Tag" value={tag} onChange={(e) => setTag(e.target.value)} />
        <label style={{ fontSize: 13 }}>
          <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} /> Show archived
        </label>
        <div aria-label="Note list" style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          {notes.length === 0 && <span style={{ color: "#a0a7b4" }}>No notes match.</span>}
          {notes.map((n) => (
            <button key={n.id} type="button" onClick={() => choose(n)} aria-pressed={selectedId === n.id} style={{ textAlign: "left", width: "100%", background: selectedId === n.id ? "#2a3040" : undefined }}>
              {n.kind === "idea" ? "Idea: " : ""}{n.title}
              {n.promotedStrategyId ? " (promoted)" : ""}
              {n.archived ? " (archived)" : ""}
            </button>
          ))}
          {hasMore && <Button onClick={showMore}>Load more notes</Button>}
        </div>
        <Dialog open={creatingNote} title="New note" onClose={() => setCreatingNote(false)}>
        <fieldset style={{ border: "none", padding: 0, display: "flex", flexDirection: "column", gap: 6 }}>
          <Select aria-label="New kind" value={draft.kind} onChange={(e) => setDraft({ ...draft, kind: e.target.value as "note" | "idea" })}>
            <option value="note">Note</option>
            <option value="idea">Idea</option>
          </Select>
          <input aria-label="New title" placeholder="Title" value={draft.title} onChange={(e) => setDraft({ ...draft, title: e.target.value })} />
          <textarea aria-label="New body" rows={3} placeholder="Markdown: # heading, **bold**, - list" value={draft.body} onChange={(e) => setDraft({ ...draft, body: e.target.value })} />
          <button type="button" onClick={() => setDraft({ ...draft, kind: "note", title: draft.title || "Opponent", body: OPPONENT_TEMPLATE, tags: draft.tags ? `${draft.tags}, opponent` : "opponent" })}>Use opponent template</button>
          <input aria-label="New tags" placeholder="Tags, comma separated" value={draft.tags} onChange={(e) => setDraft({ ...draft, tags: e.target.value })} />
          <button type="button" onClick={() => void create().then(() => setCreatingNote(false))} disabled={!draft.title.trim()}>Create</button>
        </fieldset>
        </Dialog>
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: 10, flex: 1, maxWidth: 720 }}>
        {!selected && (
          <EmptyState
            title="No note open"
            text="Notes hold scouting findings and ideas. Pick one on the left, or start with a note on your next opponent."
            action={<Button variant="primary" onClick={() => setCreatingNote(true)}>New note</Button>}
          />
        )}
        {selected && (
          <>
            <div style={{ color: "#a0a7b4", fontSize: 12 }}>
              {selected.kind === "idea" ? "Idea" : "Note"} · revision {selected.revision} · last changed {new Date(selected.updatedAtMs).toLocaleString()}
            </div>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Title</span>
              <input aria-label="Edit title" value={edit.title} onChange={(e) => setEdit({ ...edit, title: e.target.value })} />
            </label>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Text (Markdown: # heading, **bold**, - list)</span>
              <textarea aria-label="Edit body" rows={10} value={edit.body} onChange={(e) => setEdit({ ...edit, body: e.target.value })} />
            </label>
            <div style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Preview</span>
              <div aria-label="Rendered note" style={{ border: "1px solid #303641", borderRadius: 6, padding: 10, fontSize: 14 }}>
                {parseMarkdown(edit.body).map(renderBlock)}
              </div>
            </div>
            <label style={{ display: "grid", gap: 4, fontSize: 13 }}>
              <span>Tags, separated by commas</span>
              <input aria-label="Edit tags" value={edit.tags} onChange={(e) => setEdit({ ...edit, tags: e.target.value })} />
            </label>
            <div style={{ display: "flex", gap: 8 }}>
              <button type="button" onClick={() => void save()}>Save</button>
              <button type="button" onClick={() => void archiveToggle()}>{selected.archived ? "Restore" : "Archive"}</button>
            </div>
            <div style={{ fontSize: 13 }}>
              <strong>Links</strong>{" "}
              {selected.links.length === 0 ? <span style={{ color: "#a0a7b4" }}>none</span> : selected.links.map(([k, id]) => (
                <RecordLink
                  key={`${k}:${id}`}
                  label={k === "strategy" ? "Strategy" : k === "player" ? "Player" : "Match map"}
                  onOpen={
                    k === "strategy" ? (onOpenStrategy ? () => onOpenStrategy(id) : undefined)
                    : k === "player" ? (onOpenPlayer ? () => onOpenPlayer(id) : undefined)
                    : onOpenMatchMap ? () => onOpenMatchMap(id) : undefined
                  }
                />
              ))}
              <div style={{ display: "flex", gap: 6, marginTop: 4 }}>
                <Select aria-label="Link type" value={linkKind} onChange={(e) => setLinkKind(e.target.value as typeof linkKind)}>
                  <option value="strategy">Strategy</option>
                  <option value="player">Player</option>
                  <option value="match_map">Match map</option>
                </Select>
                <input aria-label="Link id" placeholder="Record id" value={linkId} onChange={(e) => setLinkId(e.target.value)} />
                <button type="button" onClick={() => void link()}>Link</button>
              </div>
            </div>
            {selected.kind === "idea" && !selected.promotedStrategyId && (
              <div style={{ fontSize: 13, display: "flex", gap: 6, alignItems: "center" }}>
                <strong>Promote to strategy</strong>
                <input aria-label="Promote map" placeholder="Map" value={promoteMap} onChange={(e) => setPromoteMap(e.target.value)} />
                <Select aria-label="Promote side" value={promoteSide} onChange={(e) => setPromoteSide(e.target.value as "attack" | "defense")}>
                  <option value="attack">Attack</option>
                  <option value="defense">Defense</option>
                </Select>
                <button type="button" onClick={() => void promote()} disabled={!promoteMap.trim()}>Promote</button>
              </div>
            )}
          </>
        )}
        {message && <p role="status" style={{ margin: 0, fontSize: 13 }}>{message}</p>}
        {error && <p role="alert" style={{ margin: 0, color: "#f0a5a5", fontSize: 13 }}>{error}</p>}
      </div>
    </section>
  );
}
