import { useEffect, useReducer, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { fittedRect, screenToImage, type Point } from "./geometry";
import { addPicture, calibrationFromTwoPoints, mapAspect, removePicture, setPicture, withBackground, withCalibration, type BoardBackground, type BoardCalibration, type BoardPicture } from "./board";
import { PictureFields } from "./PictureFields";
import { MapPictureControls } from "./MapPictureControls";
import { Button } from "../../ui/Button";
import { boardApi } from "../../services/boardApi";
import { isWireError } from "../../services/strategyApi";
import {
  addArea,
  addLine,
  setAbilityInfo,
  addMarker,
  beginDrag,
  bringToFront,
  cancelDrag,
  commit,
  deleteEntities,
  duplicateEntities,
  emptyBoard,
  endDrag,
  idsInRect,
  keyAtTime,
  layersOf,
  moveAtTime,
  moveKey,
  setStages,
  setSync,
  parseBoard,
  pasteEntities,
  pickEntities,
  redo,
  relabel,
  setPosition,
  snapPoint,
  startHistory,
  toggleLayer,
  undo,
  updateDrag,
  visibleEntities,
  type BoardDoc,
  type History,
  type Marker,
} from "./board";
import { clampTime, sceneAt, sceneWithSync, type Stage } from "./timeline";
import { ABILITY_DEFAULT_RADIUS, abilityActiveAt, abilityLabel, checkAbilityInfo, type AbilityInfo } from "./abilities";
import { AbilityEditor, AbilityFields, useCatalogNames } from "./AbilityForm";
import { ExportPanel } from "./ExportPanel";
import { PresentView } from "./PresentView";
import { useSheetImages } from "./boardImages";
import { strategyApi } from "../../services/strategyApi";
import { Select } from "../../ui/controls";

const SAVE_IDLE_MS = 750;
const SNAP_STEP = 0.025;
const W = 960;
const H = 540;
const RADIUS = 14;

export type Tool = "select" | "marker" | "line" | "arrow" | "area" | "ability";

type Action =
  | { type: "commit"; fn: (doc: BoardDoc) => BoardDoc }
  | { type: "begin" }
  | { type: "update"; fn: (doc: BoardDoc) => BoardDoc }
  | { type: "end" }
  | { type: "cancel" }
  | { type: "undo" }
  | { type: "redo" }
  | { type: "replace"; doc: BoardDoc };

function reducer(h: History, a: Action): History {
  switch (a.type) {
    case "commit":
      return commit(h, a.fn(h.present));
    case "begin":
      return beginDrag(h);
    case "update":
      return h.dragStart ? updateDrag(h, a.fn(h.present)) : h;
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

const TOOLS: { id: Tool; label: string; hint: string }[] = [
  { id: "select", label: "Select", hint: "Click to select, Shift to add, drag empty space to select several." },
  { id: "marker", label: "Marker", hint: "Click the board to place a marker." },
  { id: "line", label: "Line", hint: "Drag to draw a line." },
  { id: "arrow", label: "Arrow", hint: "Drag to draw an arrow." },
  { id: "area", label: "Area", hint: "Drag from the centre to set an area's radius." },
  { id: "ability", label: "Ability", hint: "Fill in the ability below, then click the board to place it as an estimated area." },
];

function blankAbility(): AbilityInfo {
  return { agentName: "", patchLabel: "", slot: "C", abilityName: "", delayMs: 0, durationMs: null, estimate: true, verified: false, note: "" };
}

export function BoardView({ strategyId }: { strategyId: string }) {
  const [history, dispatch] = useReducer(reducer, undefined, () => startHistory(emptyBoard()));
  const [tool, setTool] = useState<Tool>("marker");
  const [abilityDraft, setAbilityDraft] = useState<AbilityInfo>(blankAbility);
  const [abilityProblem, setAbilityProblem] = useState<string | null>(null);
  const catalog = useCatalogNames();
  const [strategyName, setStrategyName] = useState("Strategy");
  const [presenting, setPresenting] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  useEffect(() => {
    let live = true;
    strategyApi.get(strategyId).then((s) => { if (live) setStrategyName(s.name); }).catch(() => undefined);
    return () => { live = false; };
  }, [strategyId]);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const [playhead, setPlayhead] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [draft, setDraft] = useState<{ kind: "line" | "arrow" | "area" | "marquee"; a: Point; b: Point } | null>(null);
  const [loadState, setLoadState] = useState<"loading" | "ready" | "readonly" | "failed">("loading");
  const [pictureUrl, setPictureUrl] = useState<string | null>(null);
  const [scale, setScale] = useState<{ mode: "off" } | { mode: "pick"; points: Point[] } | { mode: "distance"; p1: Point; p2: Point }>({ mode: "off" });
  const [scaleMetres, setScaleMetres] = useState("");
  const [scaleProblem, setScaleProblem] = useState<string | null>(null);
  const [placing, setPlacing] = useState<{ sha: string; widthPx: number; heightPx: number } | null>(null);
  const [pictureUrls, setPictureUrls] = useState<Record<string, string>>({});
  const [selectedPicture, setSelectedPicture] = useState<string | null>(null);
  // Hashes of pictures the board uses whose files could not be read, shown instead of a blank map.
  const [missingPictures, setMissingPictures] = useState<string[]>([]);
  const [readonlyReason, setReadonlyReason] = useState("");
  const [saveText, setSaveText] = useState("Saved");
  const [saveError, setSaveError] = useState<string | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const dragRef = useRef<{ last: Point; ids: Set<string> } | null>(null);
  // A picture drag moves it or resizes it from its corner. Start and origin make each step absolute.
  const pictureDragRef = useRef<{ id: string; mode: "move" | "resize"; start: Point; origin: BoardPicture } | null>(null);
  const drawRef = useRef<{ kind: "line" | "arrow" | "area" | "marquee"; a: Point } | null>(null);
  const clipRef = useRef<BoardDoc | null>(null);
  const nextId = useRef(1);
  const revisionRef = useRef(0);
  const dirtyRef = useRef(false);
  const savingRef = useRef(false);
  const timerRef = useRef<number | undefined>(undefined);
  const saveRef = useRef<() => Promise<void>>(async () => {});
  const presentRef = useRef(history.present);
  presentRef.current = history.present;
  const writable = loadState === "ready";
  const doc = history.present;
  // Presentation mode draws the same pictures as the sheet exports.
  const presentImages = useSheetImages(strategyId, doc);

  const newId = () => `m${nextId.current++}`;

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
        const maxN = [...parsed.doc.markers, ...parsed.doc.lines, ...parsed.doc.areas].reduce((max, e) => {
          const n = Number(/^m(\d+)$/.exec(e.id)?.[1] ?? 0);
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

  // Playback: advance the playhead from elapsed time, stop at the end.
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let frame = 0;
    const tick = (now: number) => {
      const dt = now - last;
      last = now;
      setPlayhead((t) => {
        const next = t + dt;
        if (next >= doc.timeline.durationMs) {
          setPlaying(false);
          return doc.timeline.durationMs;
        }
        return Math.round(next);
      });
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, doc.timeline.durationMs]);

  // Sync points shift each track's clock. A loop is refused on save, so fall back to plain time if one exists.
  const syncedScene = sceneWithSync(doc.timeline.tracks, playhead);
  const scene = typeof syncedScene === "string" ? sceneAt(doc.timeline, playhead) : syncedScene;
  const displayAt = (id: string, base: Point): Point => scene.get(id) ?? base;

  const aspect = mapAspect(doc);
  const rect = fittedRect({ width: W, height: H }, aspect);
  const toScreen = (p: Point) => ({ x: rect.x + p.x * rect.width, y: rect.y + p.y * rect.height });
  const toImage = (e: ReactPointerEvent | PointerEvent): Point => {
    const box = svgRef.current?.getBoundingClientRect();
    const sx = box ? ((e.clientX - box.left) / box.width) * W : 0;
    const sy = box ? ((e.clientY - box.top) / box.height) * H : 0;
    return screenToImage({ x: sx, y: sy }, { container: { width: W, height: H }, imageAspect: aspect, zoom: 1, panX: 0, panY: 0 });
  };
  const pointer = (e: ReactPointerEvent | PointerEvent, snap: boolean) => {
    const p = toImage(e);
    return snap && !e.shiftKey ? snapPoint(p, SNAP_STEP) : p;
  };
  const inside = (p: Point) => p.x >= 0 && p.x <= 1 && p.y >= 0 && p.y <= 1;

  // Selecting marks or entities always clears a picture selection, and the reverse.
  const select = (ids: Set<string>) => {
    setSelected(ids);
    setSelectedPicture(null);
  };

  // Loads each lineup picture once, as a data URL, the first time the board shows it.
  useEffect(() => {
    const missing = [...new Set(doc.pictures.map((p) => p.assetSha256))].filter((sha) => !pictureUrls[sha]);
    let cancelled = false;
    for (const sha of missing) {
      strategyApi
        .imageData(strategyId, sha)
        .then((url) => {
          if (!cancelled) setPictureUrls((urls) => ({ ...urls, [sha]: url }));
        })
        .catch(() => {
          if (!cancelled) setMissingPictures((list) => (list.includes(sha) ? list : [...list, sha]));
        });
    }
    return () => {
      cancelled = true;
    };
    // Only the set of pictures matters here, not the rest of the document.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId, doc.pictures.map((p) => p.assetSha256).join(",")]);

  const commitCalibration = (cal: BoardCalibration | null) => {
    dispatch({ type: "commit", fn: (d) => withCalibration(d, cal) });
    scheduleSave();
  };
  const commitPictureRemoval = (id: string) => {
    dispatch({ type: "commit", fn: (d) => removePicture(d, id) });
    scheduleSave();
  };
  const applyScale = () => {
    if (scale.mode !== "distance" || !doc.background) return;
    const r = calibrationFromTwoPoints(scale.p1, scale.p2, Number(scaleMetres), doc.background);
    if (!r.ok) {
      setScaleProblem(r.reason);
      return;
    }
    commitCalibration(r.calibration);
    setScale({ mode: "off" });
    setScaleMetres("");
    setScaleProblem(null);
  };

  const onBackgroundDown = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (!writable || !(e.target as SVGElement).dataset.bg) return;
    const p = pointer(e, true);
    if (!inside(p)) return;
    if (placing) {
      const pic: BoardPicture = {
        id: newId(),
        assetSha256: placing.sha,
        widthPx: placing.widthPx,
        heightPx: placing.heightPx,
        position: { x: p.x, y: p.y },
        width: 0.2,
      };
      dispatch({ type: "commit", fn: (d) => addPicture(d, pic) });
      scheduleSave();
      setPlacing(null);
      return;
    }
    if (scale.mode === "pick") {
      const points = [...scale.points, p];
      const [first, second] = points;
      if (first && second) setScale({ mode: "distance", p1: first, p2: second });
      else setScale({ mode: "pick", points });
      return;
    }
    if (tool === "ability") {
      const problem = checkAbilityInfo(abilityDraft);
      if (problem) {
        setAbilityProblem(problem);
        return;
      }
      setAbilityProblem(null);
      const id = newId();
      const info: AbilityInfo = { ...abilityDraft, estimate: true };
      dispatch({ type: "commit", fn: (d) => addArea(d, { id, label: abilityLabel(info), color: "#7cd992", layer: 0, center: p, radius: ABILITY_DEFAULT_RADIUS, ability: info }) });
      scheduleSave();
      select(new Set([id]));
      return;
    }
    if (tool === "marker") {
      const id = newId();
      const marker: Marker = { id, label: `P${doc.markers.length + 1}`, color: "#67a8ff", layer: 0, position: p };
      dispatch({ type: "commit", fn: (d) => addMarker(d, marker) });
      scheduleSave();
      select(new Set([id]));
      return;
    }
    if (tool === "select") {
      drawRef.current = { kind: "marquee", a: p };
      setDraft({ kind: "marquee", a: p, b: p });
      if (!e.shiftKey) select(new Set());
      svgRef.current?.setPointerCapture(e.pointerId);
      return;
    }
    drawRef.current = { kind: tool, a: p };
    setDraft({ kind: tool, a: p, b: p });
    svgRef.current?.setPointerCapture(e.pointerId);
  };

  const onPictureDown = (e: ReactPointerEvent<SVGElement>, pic: BoardPicture, mode: "move" | "resize") => {
    e.stopPropagation();
    if (!writable || placing) return;
    select(new Set());
    setSelectedPicture(pic.id);
    pictureDragRef.current = { id: pic.id, mode, start: pointer(e, false), origin: pic };
    e.currentTarget.setPointerCapture(e.pointerId);
    dispatch({ type: "begin" });
  };

  const onEntityDown = (e: ReactPointerEvent<SVGGElement>, id: string) => {
    e.stopPropagation();
    if (!writable) return;
    const ids = e.shiftKey ? new Set([...selected, id]) : selected.has(id) ? new Set(selected) : new Set([id]);
    select(ids);
    dragRef.current = { last: pointer(e, false), ids: new Set(ids) };
    (e.currentTarget as SVGGElement).setPointerCapture(e.pointerId);
    dispatch({ type: "begin" });
  };

  const onMove = (e: ReactPointerEvent<SVGSVGElement>) => {
    const pdrag = pictureDragRef.current;
    if (pdrag) {
      // Hold Shift to place by exact fractions; otherwise positions and widths snap to the 2.5% grid.
      const raw = pointer(e, false);
      const dx = raw.x - pdrag.start.x;
      const dy = raw.y - pdrag.start.y;
      const snap = (v: number) => (e.shiftKey ? v : Math.round(v / SNAP_STEP) * SNAP_STEP);
      const patch =
        pdrag.mode === "move"
          ? { position: { x: snap(pdrag.origin.position.x + dx), y: snap(pdrag.origin.position.y + dy) } }
          : { width: snap(pdrag.origin.width + dx) };
      dispatch({ type: "update", fn: (d) => setPicture(d, pdrag.id, patch) });
      return;
    }
    const drag = dragRef.current;
    if (drag) {
      const p = pointer(e, true);
      const delta = { x: p.x - drag.last.x, y: p.y - drag.last.y };
      drag.last = p;
      const t = playhead;
      dispatch({ type: "update", fn: (d) => moveAtTime(d, drag.ids, delta, t) });
      return;
    }
    const draw = drawRef.current;
    if (draw) {
      const p = pointer(e, true);
      setDraft({ kind: draw.kind, a: draw.a, b: p });
    }
  };

  const onUp = (e: ReactPointerEvent<SVGSVGElement>) => {
    if (pictureDragRef.current) {
      pictureDragRef.current = null;
      dispatch({ type: "end" });
      scheduleSave();
      return;
    }
    if (dragRef.current) {
      dragRef.current = null;
      dispatch({ type: "end" });
      scheduleSave();
      return;
    }
    const draw = drawRef.current;
    if (!draw) return;
    drawRef.current = null;
    setDraft(null);
    const b = pointer(e, true);
    if (draw.kind === "marquee") {
      const hit = idsInRect(doc, draw.a, b);
      select(new Set([...(e.shiftKey ? selected : []), ...hit]));
      return;
    }
    const length = Math.hypot(b.x - draw.a.x, b.y - draw.a.y);
    if (draw.kind === "area") {
      if (length < 0.005) return;
      const id = newId();
      dispatch({ type: "commit", fn: (d) => addArea(d, { id, label: "Area", color: "#ffb74d", layer: 0, center: draw.a, radius: length }) });
      select(new Set([id]));
    } else {
      if (length < 0.01) return;
      const id = newId();
      dispatch({ type: "commit", fn: (d) => addLine(d, { id, color: "#e8eaed", layer: 0, from: draw.a, to: b, arrow: draw.kind === "arrow" }) });
      select(new Set([id]));
    }
    scheduleSave();
  };

  const cancelAll = () => {
    if (pictureDragRef.current) {
      pictureDragRef.current = null;
      dispatch({ type: "cancel" });
    }
    if (dragRef.current) {
      dragRef.current = null;
      dispatch({ type: "cancel" });
    }
    drawRef.current = null;
    setDraft(null);
  };

  const deleteSelection = () => {
    if (selected.size === 0) return;
    const ids = new Set(selected);
    dispatch({ type: "commit", fn: (d) => deleteEntities(d, ids) });
    select(new Set());
    scheduleSave();
  };

  // Keyboard: delete, undo/redo, copy/paste, duplicate, keyframes, play.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      const target = e.target as HTMLElement | null;
      if (target && ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName)) return;
      if (e.key === "Escape") {
        cancelAll();
        setTool("select");
      } else if (e.key === "Delete" || e.key === "Backspace") {
        if (selectedPicture) {
          if (writable) {
            commitPictureRemoval(selectedPicture);
            setSelectedPicture(null);
          }
        } else if (!dragRef.current) deleteSelection();
      } else if (selectedPicture && writable && !mod && e.key.startsWith("Arrow")) {
        // Arrow keys nudge the selected picture: 0.5% of the board, or 2.5% with Shift.
        e.preventDefault();
        const step = e.shiftKey ? 0.025 : 0.005;
        const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
        const dy = e.key === "ArrowUp" ? -step : e.key === "ArrowDown" ? step : 0;
        const id = selectedPicture;
        dispatch({
          type: "commit",
          fn: (d) => {
            const pic = d.pictures.find((x) => x.id === id);
            return pic ? setPicture(d, id, { position: { x: pic.position.x + dx, y: pic.position.y + dy } }) : d;
          },
        });
        scheduleSave();
      } else if (mod && e.key.toLowerCase() === "z") {
        e.preventDefault();
        dispatch({ type: e.shiftKey ? "redo" : "undo" });
        scheduleSave();
      } else if (mod && e.key.toLowerCase() === "y") {
        e.preventDefault();
        dispatch({ type: "redo" });
        scheduleSave();
      } else if (mod && e.key.toLowerCase() === "c") {
        e.preventDefault();
        clipRef.current = pickEntities(presentRef.current, selected);
      } else if (mod && e.key.toLowerCase() === "v" && clipRef.current) {
        e.preventDefault();
        const clip = clipRef.current;
        const id = () => newId();
        let picked = new Set<string>();
        dispatch({
          type: "commit",
          fn: (d) => {
            const out = pasteEntities(d, clip, id);
            picked = out.selection;
            return out.doc;
          },
        });
        select(picked);
        scheduleSave();
      } else if (mod && e.key.toLowerCase() === "d") {
        e.preventDefault();
        const ids = new Set(selected);
        let picked = new Set<string>();
        dispatch({
          type: "commit",
          fn: (d) => {
            const out = duplicateEntities(d, ids, newId);
            picked = out.selection;
            return out.doc;
          },
        });
        select(picked);
        scheduleSave();
      } else if (e.key === " " && !mod) {
        e.preventDefault();
        setPlaying((p) => !p);
      } else if (!mod && "vmlaqb".includes(e.key.toLowerCase()) && e.key.length === 1) {
        const map: Record<string, Tool> = { v: "select", m: "marker", l: "line", a: "arrow", q: "area", b: "ability" };
        setTool(map[e.key.toLowerCase()] ?? "select");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // Handlers read refs and the current selection, which is passed through the dependency list.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selected, selectedPicture, writable, playhead, doc]);

  const keyNow = () => {
    if (selected.size === 0) return;
    const ids = new Set([...selected].filter((id) => doc.markers.some((m) => m.id === id)));
    if (ids.size === 0) return;
    const t = playhead;
    dispatch({ type: "commit", fn: (d) => keyAtTime(d, ids, t, sceneAt(d.timeline, t)) });
    scheduleSave();
  };

  const selectedArray = [...selected];
  const [timelineError, setTimelineError] = useState<string | null>(null);
  const keyedTracks = doc.timeline.tracks;
  const labelOf = (d: BoardDoc, id: string) => {
    const m = d.markers.find((x) => x.id === id);
    return m ? m.label || id : id;
  };
  /** Applies a timeline change if it is valid; otherwise shows why it was refused and keeps the board. */
  const commitTimeline = (result: BoardDoc | string) => {
    if (typeof result === "string") {
      // Engine messages name items by ID; show the coach's labels instead.
      const named = doc.markers.reduce((text, m) => text.split(m.id).join(m.label || m.id), result);
      setTimelineError(named);
      return;
    }
    setTimelineError(null);
    dispatch({ type: "commit", fn: () => result });
    scheduleSave();
  };
  const editStages = (change: (list: Stage[]) => Stage[]) => commitTimeline(setStages(doc, change(doc.timeline.stages ?? [])));
  const single = selectedArray.length === 1 ? selectedArray[0] : undefined;
  const singleEntity = single ? visibleEntities(doc).find((e) => e.item.id === single) : undefined;
  const layers = layersOf(doc);
  const hidden = new Set(doc.hiddenLayers);

  return (
    <section aria-label="Tactical board" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      {presenting && presentImages.ready && <PresentView doc={doc} title={strategyName} images={presentImages.images} onExit={() => setPresenting(false)} />}
      {exportOpen && (
        <ExportPanel strategyId={strategyId} strategyName={strategyName} doc={doc} saved={saveText === "Saved"} />
      )}
      <div role="toolbar" aria-label="Board tools" style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap", fontSize: 13 }}>
        {TOOLS.map((t) => (
          <button key={t.id} type="button" aria-pressed={tool === t.id} title={t.hint} onClick={() => setTool(t.id)}>{t.label}</button>
        ))}
        <button type="button" onClick={() => { dispatch({ type: "undo" }); scheduleSave(); }} disabled={history.past.length === 0 || !!history.dragStart}>Undo</button>
        <button type="button" onClick={() => { dispatch({ type: "redo" }); scheduleSave(); }} disabled={history.future.length === 0 || !!history.dragStart}>Redo</button>
        <button type="button" onClick={() => setPresenting(true)}>Present</button>
        <button type="button" aria-expanded={exportOpen} onClick={() => setExportOpen((v) => !v)}>Export</button>
        <span aria-live="polite" data-testid="board-save" style={{ color: "#a0a7b4" }}>{saveText}</span>
        {saveError && <span role="alert" style={{ color: "#ff8a80" }}>{saveError}</span>}
      </div>
      <p style={{ margin: 0, fontSize: 12, color: "#a0a7b4" }}>{TOOLS.find((t) => t.id === tool)?.hint} Ctrl+C, Ctrl+V and Ctrl+D copy. Space plays. Snapping is 2.5%; hold Shift for free placement.</p>

      {loadState === "loading" && <p style={{ color: "#a0a7b4" }}>Opening board…</p>}
      {loadState === "failed" && <p role="alert" style={{ color: "#ff8a80" }}>{readonlyReason}</p>}
      {loadState === "readonly" && <p role="alert" style={{ color: "#ffd180" }}>This board is read-only here: {readonlyReason}. Nothing will be overwritten.</p>}

      <MapPictureControls
        strategyId={strategyId}
        background={doc.background}
        writable={writable}
        onChange={(bg: BoardBackground | null) => {
          dispatch({ type: "commit", fn: (d) => withBackground(d, bg) });
          scheduleSave();
        }}
        onImageUrl={setPictureUrl}
        onPlace={(img) => setPlacing({ sha: img.sha256, widthPx: img.width, heightPx: img.height })}
      />
      {missingPictures.length > 0 && (
        <p role="alert" style={{ margin: "0 0 8px", color: "#ff8a80", fontSize: 13 }}>
          {missingPictures.length === 1 ? "A picture" : `${missingPictures.length} pictures`} on this board could not be read: the file is missing from the app&apos;s files. The board keeps the reference, so nothing is lost, but the picture is not drawn.
        </p>
      )}
      {placing && (
        <p role="status" style={{ margin: "0 0 8px", color: "#a0a7b4", fontSize: 13 }}>
          Click the board to place the picture; its top-left corner goes where you click.{" "}
          <Button onClick={() => setPlacing(null)}>Cancel</Button>
        </p>
      )}
      {doc.pictures.length > 0 && (
        <ul aria-label="Pictures on the board" style={{ margin: "0 0 8px", paddingLeft: 18, fontSize: 13, color: "#a0a7b4" }}>
          {doc.pictures.map((pic, i) => (
            <li key={pic.id}>
              <Button aria-pressed={selectedPicture === pic.id} onClick={() => { select(new Set()); setSelectedPicture(pic.id); }}>
                Picture {i + 1} ({pic.widthPx}×{pic.heightPx})
              </Button>{" "}
              {writable && <Button onClick={() => commitPictureRemoval(pic.id)}>Remove</Button>}
              {writable && selectedPicture === pic.id && (
                <PictureFields
                  key={`${pic.id}:${pic.position.x}:${pic.position.y}:${pic.width}`}
                  pic={pic}
                  onCommit={(change) => {
                    dispatch({ type: "commit", fn: (d) => setPicture(d, pic.id, change) });
                    scheduleSave();
                  }}
                />
              )}
            </li>
          ))}
          {writable && selectedPicture === null && (
            <li style={{ listStyle: "none", marginLeft: -18 }}>
              Select a picture to edit it. Drag it to move, drag its blue corner to resize, or use the arrow keys (Shift for larger steps). Delete removes the selected picture.
            </li>
          )}
        </ul>
      )}
      <div aria-label="Map scale" style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", marginBottom: 8, fontSize: 13, color: "#a0a7b4" }}>
        {scale.mode === "off" && (
          <>
            <span>
              {doc.calibration?.scaleMetresPerPixel
                ? `Scale: ${doc.calibration.scaleMetresPerPixel.toFixed(3)} metres per pixel (${doc.calibration.scaleSource}).`
                : "No scale set: distances are not shown."}
            </span>
            {writable && doc.background && (
              <Button onClick={() => { setScale({ mode: "pick", points: [] }); setScaleProblem(null); }}>Set scale from two points</Button>
            )}
            {writable && doc.calibration && <Button onClick={() => commitCalibration(null)}>Clear scale</Button>}
          </>
        )}
        {scale.mode === "pick" && (
          <>
            <span>Click two points on the map picture ({scale.points.length} of 2).</span>
            <Button onClick={() => setScale({ mode: "off" })}>Cancel</Button>
          </>
        )}
        {scale.mode === "distance" && (
          <>
            <label>
              Distance between the two points, in metres{" "}
              <input
                type="number"
                min={0}
                step="any"
                aria-label="Distance in metres"
                value={scaleMetres}
                onChange={(e) => setScaleMetres(e.target.value)}
                style={{ width: 90 }}
              />
            </label>
            <Button onClick={applyScale}>Set scale</Button>
            <Button onClick={() => { setScale({ mode: "off" }); setScaleProblem(null); }}>Cancel</Button>
          </>
        )}
        {scaleProblem && <span role="alert" style={{ color: "#ff8a80" }}>{scaleProblem}</span>}
      </div>
      <div style={{ display: "flex", gap: 12, alignItems: "flex-start", flexWrap: "wrap" }}>
        <svg
          ref={svgRef}
          viewBox={`0 0 ${W} ${H}`}
          width="100%"
          style={{ maxWidth: W, flex: "1 1 640px", background: "#171a20", border: "1px solid #303641", borderRadius: 8, touchAction: "none" }}
          role="img"
          aria-label={`Board with ${doc.markers.length} markers, ${doc.lines.length} lines and ${doc.areas.length} areas. Placeholder map, no licensed art.`}
          onPointerDown={onBackgroundDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onPointerCancel={cancelAll}
        >
          <defs>
            <marker id="arrowhead" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto">
              <path d="M0,0 L8,4 L0,8 z" fill="#e8eaed" />
            </marker>
          </defs>
          <rect data-bg="1" x={rect.x} y={rect.y} width={rect.width} height={rect.height} fill="#20242c" stroke="#303641" />
          {pictureUrl && doc.background && (
            <image
              data-testid="map-picture"
              href={pictureUrl}
              x={rect.x}
              y={rect.y}
              width={rect.width}
              height={rect.height}
              preserveAspectRatio="none"
              pointerEvents="none"
            />
          )}
          {doc.pictures.map((pic) => {
            const url = pictureUrls[pic.assetSha256];
            if (!url) return null;
            const x = rect.x + pic.position.x * rect.width;
            const y = rect.y + pic.position.y * rect.height;
            const w = pic.width * rect.width;
            const h = w * (pic.heightPx / pic.widthPx);
            const isSel = selectedPicture === pic.id;
            return (
              <g key={pic.id}>
                <image
                  data-testid="lineup-picture"
                  href={url}
                  x={x}
                  y={y}
                  width={w}
                  height={h}
                  preserveAspectRatio="none"
                  pointerEvents={writable ? "visiblePainted" : "none"}
                  style={{ cursor: writable ? "move" : undefined }}
                  onPointerDown={(e) => onPictureDown(e, pic, "move")}
                />
                {isSel && (
                  <rect x={x} y={y} width={w} height={h} fill="none" stroke="#67a8ff" strokeWidth={2} strokeDasharray="6 4" pointerEvents="none" />
                )}
                {isSel && writable && (
                  <rect
                    data-testid="picture-handle"
                    x={x + w - 7}
                    y={y + h - 7}
                    width={14}
                    height={14}
                    fill="#67a8ff"
                    stroke="#0b0d10"
                    style={{ cursor: "nwse-resize" }}
                    onPointerDown={(e) => onPictureDown(e, pic, "resize")}
                  />
                )}
              </g>
            );
          })}
          {[0.25, 0.5, 0.75].map((f) => (
            <g key={f} stroke="#303641" strokeDasharray="4 6" pointerEvents="none">
              <line x1={rect.x + f * rect.width} x2={rect.x + f * rect.width} y1={rect.y} y2={rect.y + rect.height} />
              <line y1={rect.y + f * rect.height} y2={rect.y + f * rect.height} x1={rect.x} x2={rect.x + rect.width} />
            </g>
          ))}
          {visibleEntities(doc).map((ent) => {
            // Abilities drop out of the board once they expire, while the timeline is past their start.
            if (ent.kind === "area" && ent.item.ability && playhead > 0 && !abilityActiveAt(ent.item.ability, playhead)) return null;
            const isSel = selected.has(ent.item.id);
            if (ent.kind === "line") {
              const a = toScreen(ent.item.from);
              const b = toScreen(ent.item.to);
              return (
                <g key={ent.item.id} onPointerDown={(e) => onEntityDown(e, ent.item.id)} style={{ cursor: "move" }}>
                  <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke={isSel ? "#ffffff" : ent.item.color} strokeWidth={isSel ? 4 : 2.5} markerEnd={ent.item.arrow ? "url(#arrowhead)" : undefined} />
                  <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="transparent" strokeWidth={14} />
                </g>
              );
            }
            if (ent.kind === "area") {
              const c = toScreen(ent.item.center);
              const estimated = ent.item.ability?.estimate === true;
              return (
                <g key={ent.item.id} onPointerDown={(e) => onEntityDown(e, ent.item.id)} style={{ cursor: "move" }}>
                  <circle cx={c.x} cy={c.y} r={ent.item.radius * rect.width} fill={ent.item.color} fillOpacity={0.22} stroke={isSel ? "#ffffff" : ent.item.color} strokeWidth={isSel ? 3 : 1.5} strokeDasharray={estimated ? "6 4" : undefined} />
                  <text x={c.x} y={c.y + 4} textAnchor="middle" fill="#e8eaed" fontSize={12} pointerEvents="none">{ent.item.label}{estimated ? " (est.)" : ""}</text>
                </g>
              );
            }
            const m = ent.item;
            const s = toScreen(displayAt(m.id, m.position));
            return (
              <g key={m.id} transform={`translate(${s.x} ${s.y})`} style={{ cursor: "grab" }} onPointerDown={(e) => onEntityDown(e, m.id)} role="button" aria-label={`${m.label}, ${displayAt(m.id, m.position).x.toFixed(3)}, ${displayAt(m.id, m.position).y.toFixed(3)}`} tabIndex={0}>
                <circle r={RADIUS} fill={m.color} stroke={isSel ? "#ffffff" : "#0b0d10"} strokeWidth={isSel ? 3 : 1.5} />
                <text y={RADIUS + 14} textAnchor="middle" fill="#e8eaed" fontSize={12} pointerEvents="none">{m.label}</text>
              </g>
            );
          })}
          {draft && draft.kind === "marquee" && (() => {
            const a = toScreen(draft.a);
            const b = toScreen(draft.b);
            return <rect x={Math.min(a.x, b.x)} y={Math.min(a.y, b.y)} width={Math.abs(a.x - b.x)} height={Math.abs(a.y - b.y)} fill="rgba(103,168,255,0.12)" stroke="#67a8ff" strokeDasharray="4 3" pointerEvents="none" />;
          })()}
          {draft && draft.kind !== "marquee" && draft.kind !== "area" && (() => {
            const a = toScreen(draft.a);
            const b = toScreen(draft.b);
            return <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="#67a8ff" strokeWidth={2} strokeDasharray="5 4" markerEnd={draft.kind === "arrow" ? "url(#arrowhead)" : undefined} pointerEvents="none" />;
          })()}
          {draft && draft.kind === "area" && (() => {
            const c = toScreen(draft.a);
            const r = Math.hypot(draft.b.x - draft.a.x, draft.b.y - draft.a.y) * rect.width;
            return <circle cx={c.x} cy={c.y} r={r} fill="none" stroke="#ffb74d" strokeDasharray="5 4" pointerEvents="none" />;
          })()}
        </svg>

        <aside aria-label="Layers and inspector" style={{ width: 240, display: "flex", flexDirection: "column", gap: 10, fontSize: 13 }}>
          <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 8 }}>
            <legend style={{ color: "#a0a7b4" }}>Layers</legend>
            {layers.length === 0 && <span style={{ color: "#a0a7b4" }}>No items yet.</span>}
            {layers.map((l) => (
              <label key={l} style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <input type="checkbox" checked={!hidden.has(l)} onChange={() => { dispatch({ type: "commit", fn: (d) => toggleLayer(d, l) }); scheduleSave(); }} />
                Layer {l}
              </label>
            ))}
          </fieldset>

          <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 8 }}>
            <legend style={{ color: "#a0a7b4" }}>Timeline</legend>
            <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
              <button type="button" onClick={() => setPlaying((p) => !p)} aria-pressed={playing}>{playing ? "Pause" : "Play"}</button>
              <button type="button" onClick={() => { setPlaying(false); setPlayhead(0); }}>Restart</button>
              <button type="button" onClick={keyNow} disabled={!writable || selectedArray.length === 0}>Key selected here</button>
            </div>
            <label style={{ display: "flex", flexDirection: "column", marginTop: 6 }}>
              Time {(playhead / 1000).toFixed(2)} s
              <input
                type="range"
                min={0}
                max={doc.timeline.durationMs}
                step={10}
                value={playhead}
                aria-label="Playhead"
                onChange={(e) => { setPlaying(false); setPlayhead(clampTime(Number(e.target.value), doc.timeline.durationMs)); }}
              />
            </label>
            <span style={{ color: "#a0a7b4", fontSize: 12 }}>{doc.timeline.tracks.length} keyed items. Dragging a keyed marker writes a key at the playhead.</span>
            {timelineError && <p role="alert" style={{ color: "#ff8a80", margin: "6px 0 0" }}>{timelineError}</p>}

            <div aria-label="Stages" style={{ display: "flex", flexDirection: "column", gap: 4, marginTop: 8 }}>
              <strong style={{ fontSize: 12 }}>Stages</strong>
              {(doc.timeline.stages ?? []).map((st, i) => (
                <div key={i} style={{ display: "flex", gap: 4, alignItems: "center", flexWrap: "wrap" }}>
                  <input aria-label={`Stage ${i + 1} name`} value={st.name} disabled={!writable} style={{ width: 90 }}
                    onChange={(e) => editStages((list) => list.map((x, j) => (j === i ? { ...x, name: e.target.value } : x)))} />
                  <input aria-label={`Stage ${i + 1} start ms`} type="number" value={st.startMs} disabled={!writable} style={{ width: 70 }}
                    onChange={(e) => editStages((list) => list.map((x, j) => (j === i ? { ...x, startMs: Number(e.target.value) } : x)))} />
                  <input aria-label={`Stage ${i + 1} end ms`} type="number" value={st.endMs} disabled={!writable} style={{ width: 70 }}
                    onChange={(e) => editStages((list) => list.map((x, j) => (j === i ? { ...x, endMs: Number(e.target.value) } : x)))} />
                  <button type="button" disabled={!writable} onClick={() => editStages((list) => list.filter((_, j) => j !== i))}>Remove</button>
                </div>
              ))}
              <button type="button" disabled={!writable} onClick={() => {
                const stages = doc.timeline.stages ?? [];
                const start = stages.length ? stages[stages.length - 1]!.endMs : 0;
                const end = Math.min(doc.timeline.durationMs, start + 2000);
                editStages((list) => [...list, { name: `Stage ${list.length + 1}`, startMs: start, endMs: end }]);
              }}>Add stage</button>
            </div>

            {keyedTracks.length > 0 && (
              <div aria-label="Sync and trim" style={{ display: "flex", flexDirection: "column", gap: 6, marginTop: 8 }}>
                <strong style={{ fontSize: 12 }}>Sync and key times</strong>
                {keyedTracks.map((track) => (
                  <div key={track.entityId} style={{ display: "flex", flexDirection: "column", gap: 4, borderTop: "1px solid #252a33", paddingTop: 4 }}>
                    <span style={{ fontSize: 12 }}>{labelOf(doc, track.entityId)}</span>
                    <div style={{ display: "flex", gap: 4, alignItems: "center", flexWrap: "wrap" }}>
                      <label style={{ fontSize: 12 }}>Starts with
                        <Select aria-label={`${labelOf(doc, track.entityId)} starts with`} disabled={!writable} value={track.sync?.entityId ?? ""}
                          onChange={(e) => {
                            const target = e.target.value;
                            const result = target ? setSync(doc, track.entityId, { entityId: target, atMs: track.sync?.atMs ?? 0 }) : setSync(doc, track.entityId, null);
                            commitTimeline(result);
                          }}>
                          <option value="">Own clock</option>
                          {keyedTracks.filter((o) => o.entityId !== track.entityId).map((o) => (
                            <option key={o.entityId} value={o.entityId}>{labelOf(doc, o.entityId)}</option>
                          ))}
                        </Select>
                      </label>
                      {track.sync && (
                        <label style={{ fontSize: 12 }}>when it reaches ms
                          <input type="number" aria-label={`${labelOf(doc, track.entityId)} sync ms`} disabled={!writable} value={track.sync.atMs} style={{ width: 80 }}
                            onChange={(e) => commitTimeline(setSync(doc, track.entityId, { entityId: track.sync!.entityId, atMs: Number(e.target.value) }))} />
                        </label>
                      )}
                    </div>
                    <div style={{ display: "flex", gap: 4, flexWrap: "wrap" }}>
                      {track.keys.map((k, i) => (
                        <label key={i} style={{ fontSize: 12 }}>Key {i + 1} ms
                          <input type="number" aria-label={`${labelOf(doc, track.entityId)} key ${i + 1} ms`} disabled={!writable} value={k.atMs} style={{ width: 70 }}
                            onChange={(e) => commitTimeline(moveKey(doc, track.entityId, i, Number(e.target.value)))} />
                        </label>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </fieldset>
          <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 8 }}>
            <legend style={{ color: "#a0a7b4" }}>Inspector</legend>
            {selectedArray.length === 0 && <span style={{ color: "#a0a7b4" }}>Select one item to edit it. {selectedArray.length} selected.</span>}
            {selectedArray.length > 1 && <span style={{ color: "#a0a7b4" }}>{selectedArray.length} items selected.</span>}
            {singleEntity?.kind === "marker" && writable && (() => {
              const m = singleEntity.item;
              return (
                <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                  <label>Label <input value={m.label} maxLength={16} onChange={(e) => { dispatch({ type: "commit", fn: (d) => relabel(d, m.id, e.target.value) }); scheduleSave(); }} style={{ width: 120 }} /></label>
                  <label>X <input type="number" step="0.001" min={0} max={1} value={m.position.x.toFixed(3)} onChange={(e) => { dispatch({ type: "commit", fn: (d) => setPosition(d, m.id, { x: Number(e.target.value), y: m.position.y }) }); scheduleSave(); }} style={{ width: 90 }} /></label>
                  <label>Y <input type="number" step="0.001" min={0} max={1} value={m.position.y.toFixed(3)} onChange={(e) => { dispatch({ type: "commit", fn: (d) => setPosition(d, m.id, { x: m.position.x, y: Number(e.target.value) }) }); scheduleSave(); }} style={{ width: 90 }} /></label>
                </div>
              );
            })()}
            {singleEntity?.kind === "area" && singleEntity.item.ability && writable && (
              <fieldset style={{ border: "1px solid #303641", borderRadius: 6, padding: 8 }}>
                <legend>Ability</legend>
                <AbilityEditor
                  key={singleEntity.item.id}
                  info={singleEntity.item.ability}
                  catalog={catalog}
                  onSave={(next) => {
                    const id = singleEntity.item.id;
                    dispatch({ type: "commit", fn: (d) => { const r = setAbilityInfo(d, id, next); return typeof r === "string" ? d : r; } });
                    scheduleSave();
                  }}
                />
              </fieldset>
            )}
            {tool === "ability" && writable && (
              <fieldset style={{ border: "1px solid #303641", borderRadius: 6, padding: 8 }}>
                <legend>Next ability</legend>
                <AbilityFields value={abilityDraft} onChange={setAbilityDraft} catalog={catalog} />
                {abilityProblem && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{abilityProblem}</p>}
              </fieldset>
            )}
            {singleEntity?.kind === "area" && writable && (
              <label>Radius (fraction of map width)
                <input type="number" step="0.005" min={0.005} max={0.5} value={singleEntity.item.radius.toFixed(3)} onChange={(e) => { const r = Number(e.target.value); dispatch({ type: "commit", fn: (d) => ({ ...d, areas: d.areas.map((a) => (a.id === singleEntity.item.id ? { ...a, radius: Math.min(0.5, Math.max(0.005, r)) } : a)) }) }); scheduleSave(); }} style={{ width: 90 }} />
              </label>
            )}
            {selectedArray.length > 0 && writable && (
              <button type="button" style={{ marginTop: 6 }} onClick={() => { dispatch({ type: "commit", fn: (d) => bringToFront(d, selected) }); scheduleSave(); }}>Bring to front</button>
            )}
          </fieldset>

        </aside>
      </div>
      <p style={{ margin: 0, fontSize: 12, color: "#a0a7b4" }}>{doc.markers.length} markers, {doc.lines.length} lines, {doc.areas.length} areas. Positions are fractions of the map (0 to 1).</p>
    </section>
  );
}
