import { useEffect, useReducer, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { fittedRect, screenToImage, type Point } from "./geometry";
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
  startHistory,
  undo,
  updateDrag,
  type History,
  type Marker,
} from "./board";

// Keeps the board's document and history alive while its tab is not mounted. Only the active tab
// is mounted, so without this switching tabs would lose unsaved board work. Not persisted to disk yet.
let retained: History | null = null;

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
  | { type: "redo" };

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
  }
}

/**
 * Tactical board prototype. The map is a generic grid placeholder: no licensed map art is bundled.
 * Click empty space to place a marker. Drag markers to move them; Escape cancels a drag.
 */
export function BoardView() {
  const [history, dispatch] = useReducer(reducer, undefined, () => retained ?? startHistory(emptyBoard()));
  useEffect(() => {
    retained = history.dragStart ? null : history;
  }, [history]);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const svgRef = useRef<SVGSVGElement | null>(null);
  const dragRef = useRef<{ last: Point; ids: Set<string> } | null>(null);
  const nextId = useRef(1);
  const doc = history.present;
  const rect = fittedRect({ width: W, height: H }, W / H);

  const toImage = (e: ReactPointerEvent | PointerEvent): Point => {
    const box = svgRef.current?.getBoundingClientRect();
    const sx = box ? ((e.clientX - box.left) / box.width) * W : 0;
    const sy = box ? ((e.clientY - box.top) / box.height) * H : 0;
    return screenToImage({ x: sx, y: sy }, { container: { width: W, height: H }, imageAspect: W / H, zoom: 1, panX: 0, panY: 0 });
  };

  const onBackgroundDown = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (e.target !== e.currentTarget && !(e.target as SVGElement).dataset.bg) return;
    const p = toImage(e);
    if (p.x < 0 || p.x > 1 || p.y < 0 || p.y > 1) return;
    const id = `m${nextId.current++}`;
    const marker: Marker = { id, label: `P${nextId.current - 1}`, color: "#67a8ff", layer: 0, position: p };
    dispatch({ type: "commit", next: (h) => commit(h, addMarker(h.present, marker)) });
    setSelected(new Set([id]));
  };

  const onMarkerDown = (e: ReactPointerEvent<SVGGElement>, id: string) => {
    e.stopPropagation();
    const ids = selected.has(id) ? new Set(selected) : new Set([id]);
    setSelected(ids);
    dragRef.current = { last: toImage(e), ids: new Set(ids) };
    (e.currentTarget as SVGGElement).setPointerCapture(e.pointerId);
    dispatch({ type: "begin" });
  };

  const onMove = (e: ReactPointerEvent<SVGSVGElement>) => {
    const drag = dragRef.current;
    if (!drag) return;
    const p = toImage(e);
    const delta = { x: p.x - drag.last.x, y: p.y - drag.last.y };
    drag.last = p;
    dispatch({ type: "update", delta, ids: drag.ids });
  };

  const onUp = () => {
    if (!dragRef.current) return;
    dragRef.current = null;
    dispatch({ type: "end" });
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
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        dispatch({ type: e.shiftKey ? "redo" : "undo" });
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        dispatch({ type: "redo" });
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
        <span>Click the board to place a marker. Drag to move. Delete removes the selection. Ctrl+Z undoes a drag as one step. Escape cancels a drag.</span>
        <button type="button" onClick={() => dispatch({ type: "undo" })} disabled={history.past.length === 0 || !!history.dragStart}>Undo</button>
        <button type="button" onClick={() => dispatch({ type: "redo" })} disabled={history.future.length === 0 || !!history.dragStart}>Redo</button>
      </div>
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
      <p style={{ margin: 0, fontSize: 12, color: "#a0a7b4" }}>{doc.markers.length} markers. Positions are stored as fractions of the map (0 to 1).</p>
    </section>
  );
}
