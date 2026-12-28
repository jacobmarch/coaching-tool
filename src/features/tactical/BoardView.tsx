import { useEffect, useReducer, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { fittedRect, screenToImage, type Point } from "./geometry";
import { boardApi } from "../../services/boardApi";
import { isWireError } from "../../services/strategyApi";
import {
  addMarker,
  beginDrag,
  cancelDrag,
  commit,
  deleteMarkers,
  emptyBoard,
  endDrag,
  moveMarkers,
  redo,
  relabel,
  bringToFront,
  parseBoard,
  setPosition,
  snapPoint,
  startHistory,
  undo,
  updateDrag,
  type BoardDoc,
  type History,
  type Marker,
} from "./board";

const SAVE_IDLE_MS = 750;
const SNAP_STEP = 0.025;

const W = 960;
const H = 540;
const RADIUS = 14;

type Action =
  | { type: "commit"; next: (h: History) => History }
  | { type: "begin" }
  | { type: "update"; delta: Point; ids: ReadonlySet<string> }
  | { type: "end" }
  | { type: "cancel" }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "replace"; doc: BoardDoc };

function reducer(h: History, a: Action): History {
  switch (a.type) {
    case "commit":
      return a.next(h);
    case "begin":
      return beginDrag(h);
    case "update":
      return h.dragStart ? updateDrag(h, moveMarkers(h.present, a.ids, a.delta)) : h;
    case "end":
      return endDrag(h);
    case "cancel":
      return cancelDrag(h);
    case "undo":
      return undo(h);
    case "redo":
      return redo(h);
    case "replace":
      return startHistory(a.doc);
  }
}

/**
 * Tactical board prototype. The map is a generic grid placeholder: no licensed map art is bundled.
 * Click empty space to place a marker. Drag markers to move them; Escape cancels a drag.
 */
export function BoardView({ strategyId }: { strategyId: string }) {
  const [history, dispatch] = useReducer(reducer, undefined, () => startHistory(emptyBoard()));
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [loadState, setLoadState] = useState<"loading" | "ready" | "readonly" | "failed">("loading");
  const [readonlyReason, setReadonlyReason] = useState("");
  const [saveText, setSaveText] = useState("Saved");
  const [saveError, setSaveError] = useState<string | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const dragRef = useRef<{ last: Point; ids: Set<string> } | null>(null);
  const nextId = useRef(1);
  const revisionRef = useRef(0);
  const dirtyRef = useRef(false);
  const savingRef = useRef(false);
  const timerRef = useRef<number | undefined>(undefined);
  const presentRef = useRef(history.present);
  presentRef.current = history.present;
  const writable = loadState === "ready";
  const saveRef = useRef<() => Promise<void>>(async () => {});
  const doc = history.present;

  // Load the stored board. A board from a newer app is shown read-only and never overwritten.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const reply = await boardApi.get(strategyId);
        if (cancelled) return;
        revisionRef.current = reply.revision;
        if (reply.document === null) {
          setLoadState("ready");
          return;
        }
        const parsed = parseBoard(reply.document);
        if (!parsed.ok) {
          setReadonlyReason(parsed.reason);
          setLoadState("readonly");
          return;
        }
        dispatch({ type: "replace", doc: parsed.doc });
        const maxN = parsed.doc.markers.reduce((max, m) => {
          const n = Number(/^m(\d+)$/.exec(m.id)?.[1] ?? 0);
          return Math.max(max, n);
        }, 0);
        nextId.current = maxN + 1;
        setLoadState("ready");
      } catch (e: unknown) {
        if (!cancelled) {
          setReadonlyReason(isWireError(e) ? e.message : "The board could not be opened.");
          setLoadState("failed");
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [strategyId]);

  const save = async () => {
    if (savingRef.current || !dirtyRef.current || !writable) return;
    savingRef.current = true;
    dirtyRef.current = false;
    setSaveText("Saving…");
    try {
      const reply = await boardApi.save(strategyId, revisionRef.current, JSON.stringify(presentRef.current));
      revisionRef.current = reply.revision;
      setSaveError(null);
      setSaveText(dirtyRef.current ? "Unsaved changes" : "Saved");
    } catch (e: unknown) {
      dirtyRef.current = true;
      setSaveText("Not saved");
      setSaveError(
        isWireError(e) && e.code === "stale_revision"
          ? "This board changed in another window. Reopen it to see the newer version."
          : isWireError(e) ? e.message : "The board did not save.",
      );
    } finally {
      savingRef.current = false;
      // A failed save waits for the next edit or a manual retry instead of looping forever.
    }
  };

  saveRef.current = save;

  // Called after every user edit. Schedules one save after a short idle period.
  const scheduleSave = () => {
    if (!writable) return;
    dirtyRef.current = true;
    setSaveText("Unsaved changes");
    window.clearTimeout(timerRef.current);
    timerRef.current = window.setTimeout(() => {
      timerRef.current = undefined;
      void saveRef.current();
    }, SAVE_IDLE_MS);
  };

  // Leaving the tab: push any pending change out before unmounting.
  useEffect(() => {
    return () => {
      window.clearTimeout(timerRef.current);
      if (dirtyRef.current) void saveRef.current();
    };
  }, []);
  const rect = fittedRect({ width: W, height: H }, W / H);

  const toImage = (e: ReactPointerEvent | PointerEvent): Point => {
    const box = svgRef.current?.getBoundingClientRect();
    const sx = box ? ((e.clientX - box.left) / box.width) * W : 0;
    const sy = box ? ((e.clientY - box.top) / box.height) * H : 0;
    return screenToImage({ x: sx, y: sy }, { container: { width: W, height: H }, imageAspect: W / H, zoom: 1, panX: 0, panY: 0 });
  };

  const onBackgroundDown = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (!writable) return;
    if (e.target !== e.currentTarget && !(e.target as SVGElement).dataset.bg) return;
    const p = snapPoint(toImage(e), e.shiftKey ? 0 : SNAP_STEP);
    if (p.x < 0 || p.x > 1 || p.y < 0 || p.y > 1) return;
    const id = `m${nextId.current++}`;
    const marker: Marker = { id, label: `P${nextId.current - 1}`, color: "#67a8ff", layer: 0, position: p };
    dispatch({ type: "commit", next: (h) => commit(h, addMarker(h.present, marker)) });
    scheduleSave();
    setSelected(new Set([id]));
  };

  const onMarkerDown = (e: ReactPointerEvent<SVGGElement>, id: string) => {
    e.stopPropagation();
    if (!writable) return;
    const ids = selected.has(id) ? new Set(selected) : new Set([id]);
    setSelected(ids);
    dragRef.current = { last: toImage(e), ids: new Set(ids) };
    (e.currentTarget as SVGGElement).setPointerCapture(e.pointerId);
    dispatch({ type: "begin" });
  };

  const onMove = (e: ReactPointerEvent<SVGSVGElement>) => {
    const drag = dragRef.current;
    if (!drag) return;
    const p = e.shiftKey ? toImage(e) : snapPoint(toImage(e), 0);
    const delta = { x: p.x - drag.last.x, y: p.y - drag.last.y };
    drag.last = p;
    dispatch({ type: "update", delta, ids: drag.ids });
  };

  const onUp = () => {
    if (!dragRef.current) return;
    dragRef.current = null;
    dispatch({ type: "end" });
    scheduleSave();
  };

  // Escape cancels a drag in progress. Delete removes the selection as one undoable edit.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && dragRef.current) {
        dragRef.current = null;
        dispatch({ type: "cancel" });
      } else if ((e.key === "Delete" || e.key === "Backspace") && selected.size > 0 && !dragRef.current) {
        const ids = new Set(selected);
        dispatch({ type: "commit", next: (h) => commit(h, deleteMarkers(h.present, ids)) });
        setSelected(new Set());
        scheduleSave();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        dispatch({ type: e.shiftKey ? "redo" : "undo" });
        scheduleSave();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        dispatch({ type: "redo" });
        scheduleSave();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selected]);

  const toScreen = (p: Point) => ({ x: rect.x + p.x * rect.width, y: rect.y + p.y * rect.height });
  const sorted = [...doc.markers].sort((a, b) => a.layer - b.layer);

  return (
    <section aria-label="Tactical board" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <div style={{ display: "flex", gap: 8, alignItems: "center", fontSize: 13, color: "#a0a7b4" }}>
        <span aria-live="polite" data-testid="board-save">{saveText}</span>
        {saveError && <span role="alert" style={{ color: "#ff8a80" }}>{saveError}</span>}
        <span>Click the board to place a marker. Drag to move. Delete removes the selection. Ctrl+Z undoes a drag as one step. Escape cancels a drag.</span>
        <button type="button" onClick={() => { dispatch({ type: "undo" }); scheduleSave(); }} disabled={history.past.length === 0 || !!history.dragStart}>Undo</button>
        <button type="button" onClick={() => { dispatch({ type: "redo" }); scheduleSave(); }} disabled={history.future.length === 0 || !!history.dragStart}>Redo</button>
      </div>
      {loadState === "loading" && <p style={{ color: "#a0a7b4" }}>Opening board…</p>}
      {loadState === "failed" && <p role="alert" style={{ color: "#ff8a80" }}>{readonlyReason}</p>}
      {loadState === "readonly" && (
        <p role="alert" style={{ color: "#ffd180" }}>
          This board is read-only here: {readonlyReason}. Nothing will be overwritten.
        </p>
      )}
      <svg
        ref={svgRef}
        viewBox={`0 0 ${W} ${H}`}
        width="100%"
        style={{ maxWidth: W, background: "#171a20", border: "1px solid #303641", borderRadius: 8, touchAction: "none" }}
        role="img"
        aria-label={`Board with ${doc.markers.length} markers. Placeholder map, no licensed art.`}
        onPointerDown={onBackgroundDown}
        onPointerMove={onMove}
        onPointerUp={onUp}
        onPointerCancel={() => { dragRef.current = null; dispatch({ type: "cancel" }); }}
      >
        <rect data-bg="1" x={rect.x} y={rect.y} width={rect.width} height={rect.height} fill="#20242c" stroke="#303641" />
        {[0.25, 0.5, 0.75].map((f) => (
          <g key={f} stroke="#303641" strokeDasharray="4 6" pointerEvents="none">
            <line x1={rect.x + f * rect.width} x2={rect.x + f * rect.width} y1={rect.y} y2={rect.y + rect.height} />
            <line y1={rect.y + f * rect.height} y2={rect.y + f * rect.height} x1={rect.x} x2={rect.x + rect.width} />
          </g>
        ))}
        {sorted.map((m) => {
          const s = toScreen(m.position);
          const isSel = selected.has(m.id);
          return (
            <g key={m.id} transform={`translate(${s.x} ${s.y})`} style={{ cursor: "grab" }} onPointerDown={(e) => onMarkerDown(e, m.id)} role="button" aria-label={`${m.label}, ${m.position.x.toFixed(3)}, ${m.position.y.toFixed(3)}`} tabIndex={0}>
              <circle r={RADIUS} fill={m.color} stroke={isSel ? "#ffffff" : "#0b0d10"} strokeWidth={isSel ? 3 : 1.5} />
              <text y={RADIUS + 14} textAnchor="middle" fill="#e8eaed" fontSize={12} pointerEvents="none">{m.label}</text>
            </g>
          );
        })}
      </svg>
      {selected.size === 1 && (() => {
        const id = [...selected][0] ?? "";
        const m = doc.markers.find((x) => x.id === id);
        if (!m || !writable) return null;
        return (
          <fieldset style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", border: "1px solid #303641", borderRadius: 8, padding: 8 }}>
            <legend style={{ fontSize: 12, color: "#a0a7b4" }}>Inspector</legend>
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>Label
              <input value={m.label} maxLength={16} onChange={(e) => { dispatch({ type: "commit", next: (h) => commit(h, relabel(h.present, id, e.target.value)) }); scheduleSave(); }} />
            </label>
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>X
              <input type="number" step="0.001" min={0} max={1} value={m.position.x.toFixed(3)} onChange={(e) => { dispatch({ type: "commit", next: (h) => commit(h, setPosition(h.present, id, { x: Number(e.target.value), y: m.position.y })) }); scheduleSave(); }} style={{ width: 90 }} />
            </label>
            <label style={{ display: "flex", gap: 4, alignItems: "center" }}>Y
              <input type="number" step="0.001" min={0} max={1} value={m.position.y.toFixed(3)} onChange={(e) => { dispatch({ type: "commit", next: (h) => commit(h, setPosition(h.present, id, { x: m.position.x, y: Number(e.target.value) })) }); scheduleSave(); }} style={{ width: 90 }} />
            </label>
            <button type="button" onClick={() => { dispatch({ type: "commit", next: (h) => commit(h, bringToFront(h.present, new Set([id]))) }); scheduleSave(); }}>Bring to front</button>
          </fieldset>
        );
      })()}
      <p style={{ margin: 0, fontSize: 12, color: "#a0a7b4" }}>{doc.markers.length} markers. Positions are stored as fractions of the map (0 to 1). Placement and drags snap to a 2.5% grid. Hold Shift for free placement.</p>
    </section>
  );
}
