// Precise entry for a lineup picture's position and width, as percentages of the board. Each field
// commits on Enter or when it loses focus, so one edit is one undo step. Bad input is refused and
// the field goes back to the current value.

import { useState } from "react";
import type { BoardPicture } from "./board";

export interface PictureChange {
  position?: { x: number; y: number };
  width?: number;
}

type Field = "x" | "y" | "width";

const LABELS: Record<Field, string> = { x: "Left (%)", y: "Top (%)", width: "Width (%)" };

function percentOf(field: Field, pic: BoardPicture): number {
  return field === "width" ? pic.width * 100 : pic.position[field] * 100;
}

export function PictureFields({ pic, onCommit }: { pic: BoardPicture; onCommit: (change: PictureChange) => void }) {
  const fields: Field[] = ["x", "y", "width"];
  const [text, setText] = useState<Record<Field, string>>({
    x: percentOf("x", pic).toFixed(1),
    y: percentOf("y", pic).toFixed(1),
    width: percentOf("width", pic).toFixed(1),
  });
  const [problem, setProblem] = useState<string | null>(null);

  const commit = (field: Field) => {
    const value = Number(text[field]);
    if (text[field].trim() === "" || !Number.isFinite(value) || value < 0 || value > 100) {
      setProblem(`${LABELS[field]} must be a number from 0 to 100.`);
      setText((t) => ({ ...t, [field]: percentOf(field, pic).toFixed(1) }));
      return;
    }
    setProblem(null);
    if (Math.abs(value - percentOf(field, pic)) < 0.05) return;
    if (field === "width") onCommit({ width: value / 100 });
    else onCommit({ position: { ...pic.position, [field]: value / 100 } });
  };

  return (
    <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end", margin: "4px 0 8px" }}>
      {fields.map((field) => (
        <label key={field} style={{ display: "flex", flexDirection: "column", fontSize: 12, color: "#a0a7b4" }}>
          {LABELS[field]}
          <input
            type="number"
            inputMode="decimal"
            min={0}
            max={100}
            step={0.5}
            value={text[field]}
            onChange={(e) => setText((t) => ({ ...t, [field]: e.target.value }))}
            onBlur={() => commit(field)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                commit(field);
              }
            }}
            style={{ width: 86, font: "inherit", background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6, padding: "2px 6px" }}
          />
        </label>
      ))}
      {problem && <span role="alert" style={{ color: "#ff8a80", fontSize: 12 }}>{problem}</span>}
    </div>
  );
}
