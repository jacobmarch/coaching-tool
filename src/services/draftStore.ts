// Local copies of unsaved edits (T26 draft recovery). A draft is written on every edit, so a crash
// between edits and the next save does not lose text. The database remains the only saved record.
// Drafts live in the webview's local storage and are removed once a save has covered them.
import type { StrategyDraft } from "../contracts/types";

export interface StoredDraft {
  /** The saved revision this edit started from. */
  baseRevision: number;
  savedAtMs: number;
  draft: StrategyDraft;
}

export type DraftRecovery =
  | { kind: "none" }
  | { kind: "recoverable"; stored: StoredDraft }
  | { kind: "newerRevisionExists"; stored: StoredDraft; currentRevision: number };

export const strategyDraftKey = (strategyId: string): string => `coach.draft.strategy.${strategyId}`;

function isDraft(value: unknown): value is StrategyDraft {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.name === "string" &&
    typeof v.map === "string" &&
    (v.side === "attack" || v.side === "defense") &&
    typeof v.objective === "string" &&
    typeof v.noteMarkdown === "string"
  );
}

/** Reads a stored draft. Anything that is not a well-formed draft is treated as absent. */
export function parseStoredDraft(raw: string | null): StoredDraft | null {
  if (raw === null) return null;
  try {
    const v = JSON.parse(raw) as Record<string, unknown>;
    if (
      typeof v.baseRevision === "number" &&
      Number.isInteger(v.baseRevision) &&
      v.baseRevision >= 1 &&
      typeof v.savedAtMs === "number" &&
      isDraft(v.draft)
    ) {
      return { baseRevision: v.baseRevision, savedAtMs: v.savedAtMs, draft: v.draft };
    }
    return null;
  } catch {
    return null;
  }
}

/**
 * Decides what to offer on open. A draft from the current revision can be recovered. A draft whose
 * base is older than the saved revision is never applied over it: the coach is shown that a newer
 * version exists and can keep or discard the old text.
 */
export function classifyDraft(stored: StoredDraft | null, currentRevision: number): DraftRecovery {
  if (!stored) return { kind: "none" };
  if (stored.baseRevision === currentRevision) return { kind: "recoverable", stored };
  if (stored.baseRevision < currentRevision) {
    return { kind: "newerRevisionExists", stored, currentRevision };
  }
  // A draft from a higher revision than the saved one cannot come from this database. Refuse it.
  return { kind: "none" };
}

/** Writes a draft. Storage failures (full or blocked) are reported to the caller, not thrown. */
export function writeDraft(strategyId: string, stored: StoredDraft): boolean {
  try {
    window.localStorage.setItem(strategyDraftKey(strategyId), JSON.stringify(stored));
    return true;
  } catch {
    return false;
  }
}

export function readDraft(strategyId: string): StoredDraft | null {
  try {
    return parseStoredDraft(window.localStorage.getItem(strategyDraftKey(strategyId)));
  } catch {
    return null;
  }
}

export function clearDraft(strategyId: string): void {
  try {
    window.localStorage.removeItem(strategyDraftKey(strategyId));
  } catch {
    // Nothing to clear if storage is unavailable.
  }
}
