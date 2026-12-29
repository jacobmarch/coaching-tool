// Wire types mirrored from the Rust `coach-core` crate (crates/coach-core/src/strategy.rs).
// Keep field names and nullability in step by hand for now. A shared-fixture parity test is
// still open under T01 in docs/TASKS.md.

export type Side = "attack" | "defense";

export interface StrategyDraft {
  name: string;
  map: string;
  side: Side;
  objective: string;
  noteMarkdown: string;
}

export interface StrategySummary {
  id: string;
  name: string;
  map: string;
  side: Side;
  revision: number;
  updatedAtMs: number;
}

export interface Strategy extends StrategySummary {
  objective: string;
  noteMarkdown: string;
  /** The linked composition, or null when none is linked. */
  compositionId: string | null;
  /** The strategy this was duplicated from, or null. */
  copiedFromId: string | null;
  /** The source's revision when the copy was made, or null. */
  copiedFromRevision: number | null;
}

export interface WireError {
  code: "not_found" | "stale_revision" | "validation" | "storage" | "migration" | "unavailable";
  message: string;
  retryable: boolean;
}

export const LIMITS = {
  nameChars: 120,
  mapChars: 64,
  objectiveChars: 240,
  noteBytes: 200_000,
} as const;

/** Mirrors the Rust validation so obvious errors show before a round trip. Rust stays authoritative. */
export function validateDraft(draft: StrategyDraft): Partial<Record<keyof StrategyDraft, string>> {
  const errors: Partial<Record<keyof StrategyDraft, string>> = {};
  const name = draft.name.trim();
  if (name.length === 0) errors.name = "Give the strategy a name.";
  else if ([...name].length > LIMITS.nameChars) errors.name = "Use 120 characters or fewer.";
  if ([...draft.map.trim()].length > LIMITS.mapChars) errors.map = "Use 64 characters or fewer.";
  if ([...draft.objective.trim()].length > LIMITS.objectiveChars)
    errors.objective = "Use 240 characters or fewer.";
  if (new TextEncoder().encode(draft.noteMarkdown).length > LIMITS.noteBytes)
    errors.noteMarkdown = "The note is larger than 200 KB.";
  return errors;
}
