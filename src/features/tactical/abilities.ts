// Ability placements on the board (T12). An ability is an area that also records which agent and
// ability it is, the values the coach used and whether those values are estimates. The values are
// copied onto the board, so a later catalog change never rewrites a published version.

export const ABILITY_SLOTS = ["C", "Q", "E", "X"] as const;
export type AbilitySlot = (typeof ABILITY_SLOTS)[number];

/** A new ability's radius before the coach sets one, as a fraction of map width. Always an estimate. */
export const ABILITY_DEFAULT_RADIUS = 0.06;
/** Upper bound on activation delay and duration, matching the Rust validation. */
export const ABILITY_MAX_MS = 600_000;
export const ABILITY_NOTE_MAX = 500;

export interface AbilityInfo {
  agentName: string;
  patchLabel: string;
  slot: AbilitySlot;
  abilityName: string;
  /** Milliseconds from the start of the timeline before the ability becomes active. */
  delayMs: number;
  /** Null when the duration is unknown. An unknown duration stays active from the delay onward. */
  durationMs: number | null;
  /** The coach typed or copied approximate values. Shown with a dashed outline. */
  estimate: boolean;
  /** Set only from a recorded source. No source is recorded yet, so this is false for every ability. */
  verified: boolean;
  note: string;
}

/**
 * Whether an ability is active at a time. Half-open: active from its delay up to, not including,
 * delay plus duration. At exactly the expiry time it is no longer active.
 */
export function abilityActiveAt(info: AbilityInfo, tMs: number): boolean {
  if (tMs < info.delayMs) return false;
  if (info.durationMs === null) return true;
  return tMs < info.delayMs + info.durationMs;
}

/** The time an ability expires, or null when its duration is unknown. */
export function expiresAtMs(info: AbilityInfo): number | null {
  return info.durationMs === null ? null : info.delayMs + info.durationMs;
}

/** Checks the coach's entries. Returns the first problem as a message, or null when all is well. */
export function checkAbilityInfo(info: AbilityInfo): string | null {
  if (!info.agentName.trim()) return "Choose or type the agent.";
  if (!info.abilityName.trim()) return "Name the ability.";
  if (info.abilityName.length > 120 || info.agentName.length > 120 || info.patchLabel.length > 120) {
    return "Names must be 120 characters or fewer.";
  }
  if (!(ABILITY_SLOTS as readonly string[]).includes(info.slot)) return "The slot must be C, Q, E or X.";
  if (!Number.isInteger(info.delayMs) || info.delayMs < 0 || info.delayMs > ABILITY_MAX_MS) {
    return "The delay must be a whole number of milliseconds from 0 to 600000.";
  }
  if (info.durationMs !== null && (!Number.isInteger(info.durationMs) || info.durationMs < 0 || info.durationMs > ABILITY_MAX_MS)) {
    return "The duration must be a whole number of milliseconds from 0 to 600000, or blank when unknown.";
  }
  if (info.note.length > ABILITY_NOTE_MAX) return `The note must be ${ABILITY_NOTE_MAX} characters or fewer.`;
  return null;
}

/** A short label for the board, such as "Smoke (C)". */
export function abilityLabel(info: AbilityInfo): string {
  return `${info.abilityName} (${info.slot})`;
}

/** Reads a stored ability, or null when the stored value is missing or malformed. */
export function parseAbilityInfo(raw: unknown): AbilityInfo | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Partial<AbilityInfo>;
  const info: AbilityInfo = {
    agentName: String(r.agentName ?? ""),
    patchLabel: String(r.patchLabel ?? ""),
    slot: (ABILITY_SLOTS as readonly string[]).includes(String(r.slot)) ? (r.slot as AbilitySlot) : "C",
    abilityName: String(r.abilityName ?? ""),
    delayMs: typeof r.delayMs === "number" ? r.delayMs : 0,
    durationMs: typeof r.durationMs === "number" ? r.durationMs : null,
    estimate: r.estimate === true,
    verified: r.verified === true,
    note: String(r.note ?? ""),
  };
  return checkAbilityInfo(info) === null ? info : null;
}
