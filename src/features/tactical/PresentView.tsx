// Presentation mode for the board (T13). Full window, 16:9, with no editing controls and no notes.
// Keys: Space plays or pauses, Left and Right step one second, Home restarts, Escape exits.
// The sheet is redrawn at most 20 times a second while playing, which is enough for a board.

import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../ui/Button";
import type { BoardDoc } from "./board";
import { boardSvg, svgDataUrl, type SheetImages, type SheetOptions } from "./sheet";

const REDRAW_MS = 50;

export function PresentView({ doc, title, images, onExit }: { doc: BoardDoc; title: string; images: SheetImages; onExit: () => void }) {
  const [playhead, setPlayhead] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [hidden, setHidden] = useState<number[]>([]);
  const [showTitle, setShowTitle] = useState(true);
  const [instructions, setInstructions] = useState("");
  const [showInstructions, setShowInstructions] = useState(false);
  const exitRef = useRef(onExit);
  exitRef.current = onExit;
  const duration = doc.timeline.durationMs;
  const layers = useMemo(() => {
    const set = new Set<number>();
    for (const e of [...doc.markers, ...doc.lines, ...doc.areas]) set.add(e.layer);
    return [...set].sort((a, b) => a - b);
  }, [doc]);

  // Playback advances from elapsed time, so a slow frame does not slow the clock.
  useEffect(() => {
    if (!playing) return;
    let last = performance.now();
    let frame = 0;
    const tick = (now: number) => {
      const dt = now - last;
      last = now;
      setPlayhead((t) => {
        const next = t + dt;
        if (next >= duration) {
          setPlaying(false);
          return duration;
        }
        return next;
      });
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, duration]);

  // Keys. Ignored while typing in the instructions box.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLInputElement;
      if (e.key === "Escape") {
        exitRef.current();
        return;
      }
      if (typing) return;
      if (e.key === " ") {
        e.preventDefault();
        setPlaying((p) => !p);
      } else if (e.key === "ArrowRight") {
        setPlayhead((t) => Math.min(duration, t + 1000));
      } else if (e.key === "ArrowLeft") {
        setPlayhead((t) => Math.max(0, t - 1000));
      } else if (e.key === "Home") {
        setPlaying(false);
        setPlayhead(0);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [duration]);

  // Redraw the sheet at a limited rate while the clock moves.
  const [drawnAt, setDrawnAt] = useState(0);
  useEffect(() => {
    if (!playing || Math.abs(playhead - drawnAt) >= REDRAW_MS) setDrawnAt(playhead);
  }, [playhead, playing, drawnAt]);
  const sheetOpts: SheetOptions = {
    title,
    instructions,
    showTitle,
    showInstructions,
    playheadMs: playing || playhead > 0 ? drawnAt : null,
    hiddenLayers: hidden,
    width: 1920,
    height: 1080,
    images,
  };
  const svg = boardSvg(doc, sheetOpts);

  const toggleLayer = (layer: number) => setHidden((h) => (h.includes(layer) ? h.filter((x) => x !== layer) : [...h, layer]));

  return (
    <div role="dialog" aria-modal="true" aria-label="Presentation mode" style={{ position: "fixed", inset: 0, background: "#000", zIndex: 50, display: "flex", flexDirection: "column" }}>
      <div style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", minHeight: 0 }}>
        <img
          alt={`${title} board, ${(playhead / 1000).toFixed(1)} seconds`}
          src={svgDataUrl(svg)}
          style={{ width: "min(100vw, calc(100vh * 16 / 9))", height: "auto", aspectRatio: "16 / 9" }}
        />
      </div>
      <div role="toolbar" aria-label="Presentation controls" style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", padding: 8, background: "#171a20", color: "#e8eaed", fontSize: 13 }}>
        <Button onClick={() => setPlaying((p) => !p)}>{playing ? "Pause (Space)" : "Play (Space)"}</Button>
        <Button onClick={() => { setPlaying(false); setPlayhead(0); }}>Restart (Home)</Button>
        <span aria-live="polite">{(playhead / 1000).toFixed(1)} s of {(duration / 1000).toFixed(1)} s</span>
        <label><input type="checkbox" checked={showTitle} onChange={(e) => setShowTitle(e.target.checked)} /> Title</label>
        <label><input type="checkbox" checked={showInstructions} onChange={(e) => setShowInstructions(e.target.checked)} /> Instructions</label>
        {layers.map((layer) => (
          <label key={layer}>
            <input type="checkbox" checked={!hidden.includes(layer)} onChange={() => toggleLayer(layer)} /> Layer {layer}
          </label>
        ))}
        {showInstructions && (
          <label style={{ display: "flex", gap: 4, alignItems: "center" }}>
            Instructions (one per line)
            <textarea rows={2} value={instructions} onChange={(e) => setInstructions(e.target.value)} style={{ font: "inherit", background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 }} />
          </label>
        )}
        <span style={{ marginLeft: "auto" }}>
          <Button onClick={onExit}>Exit (Esc)</Button>
        </span>
      </div>
    </div>
  );
}
