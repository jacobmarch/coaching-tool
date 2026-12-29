// Pure helpers for the practice screen. No Tauri calls here, so they can be tested directly.
import type { ActivityInput, ActivityRow, Attendance } from "../../services/practiceApi";

export const ACTIVITY_KIND_LABELS: Record<string, string> = {
  warmup: "Warm-up",
  drill: "Drill",
  strategy: "Strategy",
  review: "Review",
  scrim: "Scrim",
  other: "Other",
};

export const ATTENDANCE_LABELS: Record<string, string> = {
  present: "Present",
  late: "Late",
  absent: "Absent",
  excused: "Excused",
};

/** Moves the item at `index` one place up (-1) or down (+1). Out-of-range moves return a copy unchanged. */
export function moveItem<T>(items: readonly T[], index: number, direction: -1 | 1): T[] {
  const target = index + direction;
  if (index < 0 || index >= items.length || target < 0 || target >= items.length) return [...items];
  const next = [...items];
  const [moved] = next.splice(index, 1);
  if (moved === undefined) return [...items];
  next.splice(target, 0, moved);
  return next;
}

/** Sum of durations, so the total always matches the rows shown. */
export function totalMinutes(items: readonly { durationMin: number }[]): number {
  return items.reduce((sum, a) => sum + a.durationMin, 0);
}

/** "1 h 05 min" for 65, "20 min" for 20, "0 min" for 0. */
export function formatMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  if (h === 0) return `${m} min`;
  return `${h} h ${String(m).padStart(2, "0")} min`;
}

/** Turns editable rows into the wire shape: trimmed titles and no duplicate players. */
export function toActivityInputs(rows: readonly ActivityRow[]): ActivityInput[] {
  return rows.map((r) => ({
    title: r.title.trim(),
    durationMin: r.durationMin,
    kind: r.kind,
    strategyId: r.strategyId,
    markerId: r.markerId,
    note: r.note,
    playerIds: [...new Set(r.playerIds)],
    done: r.done,
  }));
}

/** Returns a reason the activity cannot be saved yet, or null when it can. */
export function activityProblem(row: Pick<ActivityRow, "title" | "durationMin">): string | null {
  if (row.title.trim() === "") return "Give the activity a title.";
  if (!Number.isInteger(row.durationMin) || row.durationMin < 0 || row.durationMin > 1440) {
    return "Duration must be a whole number of minutes from 0 to 1440.";
  }
  return null;
}

/** Keeps only the players whose attendance was recorded. Empty means not recorded. */
export function attendanceRows(map: Record<string, string>): Attendance[] {
  return Object.entries(map)
    .filter(([, status]) => status !== "")
    .map(([playerId, status]) => ({ playerId, status }));
}
