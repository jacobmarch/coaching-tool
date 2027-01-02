// Pure helpers for a parsed VALORANT replay. The parser fills ReplayPreview; nothing here reads files.
// Unknown values stay null. Nothing is guessed: a round winner, player name or match date is filled
// by the person importing.

import type { Outcome, SessionKind } from "../../services/matchApi";

export interface ReplayPlayer {
  /** Account subject UUID. Null until the reader provides it. */
  subject: string | null;
  /** Character NetGUID used by kill events and movement rows. */
  characterGuid: number;
  /** Display name, or null when the replay does not carry it. */
  name: string | null;
}

export interface ReplayDeath {
  timeMs: number;
  killerGuid: number;
  victimGuid: number;
}

export interface PositionSample {
  timeMs: number;
  x: number;
  y: number;
  yaw: number;
}

export interface ReplayPreview {
  sourceName: string;
  /** Null until the reader provides it. */
  replayBuild: string | null;
  /** Null until the reader provides it; the person types the map. */
  mapName: string | null;
  durationMs: number;
  players: ReplayPlayer[];
  /** Round start times in milliseconds, in order. */
  roundStartsMs: number[];
  deaths: ReplayDeath[];
  plantsMs: number[];
  /** Position samples per character GUID, sorted by time and thinned before they reach the UI. */
  tracks: Record<string, PositionSample[]>;
}

export interface RoundWindow {
  roundNo: number;
  startMs: number;
  endMs: number;
}

/** A round runs from its start to the next round's start, or to the end of the replay. */
export function roundWindows(preview: ReplayPreview): RoundWindow[] {
  return preview.roundStartsMs.map((startMs, index) => ({
    roundNo: index + 1,
    startMs,
    endMs: preview.roundStartsMs[index + 1] ?? preview.durationMs,
  }));
}

export function deathsInRound(preview: ReplayPreview, window: RoundWindow): ReplayDeath[] {
  return preview.deaths.filter((d) => d.timeMs >= window.startMs && d.timeMs < window.endMs);
}

/** Last sample at or before timeMs. Returns null when the last sample is older than maxGapMs. */
export function positionAt(track: PositionSample[], timeMs: number, maxGapMs = 5000): PositionSample | null {
  let lo = 0;
  let hi = track.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    const probe = track[mid];
    if (probe !== undefined && probe.timeMs <= timeMs) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  const sample = found < 0 ? undefined : track[found];
  if (sample === undefined) return null;
  return timeMs - sample.timeMs > maxGapMs ? null : sample;
}

export function positionsAt(preview: ReplayPreview, timeMs: number): Record<string, PositionSample> {
  const out: Record<string, PositionSample> = {};
  for (const [guid, track] of Object.entries(preview.tracks)) {
    const sample = positionAt(track, timeMs);
    if (sample) out[guid] = sample;
  }
  return out;
}

export interface ImportInput {
  sessionName: string;
  opponent: string;
  kind: SessionKind;
  /** YYYY-MM-DD. Defaults to today and is editable. */
  playedOn: string;
  mapName: string;
  /** Round outcome by round number. A null or missing value means the person has not filled it in. */
  outcomes: Record<number, Outcome | null | undefined>;
}

export interface ImportDraft {
  session: { name: string; opponent: string; kind: SessionKind; playedOn: string };
  mapName: string;
  rounds: { roundNo: number; outcome: Outcome }[];
}

export type ImportProblem = "name_required" | "opponent_required" | "bad_date" | "map_required" | "rounds_unresolved";

export function defaultPlayedOn(now: Date): string {
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;

/** Returns a draft, or the problems that block saving. Every round must have an outcome. */
export function buildImportDraft(
  preview: ReplayPreview,
  input: ImportInput,
): { draft: ImportDraft } | { problems: ImportProblem[] } {
  const problems: ImportProblem[] = [];
  if (!input.sessionName.trim()) problems.push("name_required");
  if (!input.opponent.trim()) problems.push("opponent_required");
  if (!DATE_RE.test(input.playedOn) || Number.isNaN(Date.parse(input.playedOn))) problems.push("bad_date");
  if (!input.mapName.trim()) problems.push("map_required");

  const rounds: { roundNo: number; outcome: Outcome }[] = [];
  for (const window of roundWindows(preview)) {
    const outcome = input.outcomes[window.roundNo];
    if (outcome === "win" || outcome === "loss") {
      rounds.push({ roundNo: window.roundNo, outcome });
    } else {
      problems.push("rounds_unresolved");
      break;
    }
  }
  if (problems.length > 0) return { problems };
  return {
    draft: {
      session: {
        name: input.sessionName.trim(),
        opponent: input.opponent.trim(),
        kind: input.kind,
        playedOn: input.playedOn,
      },
      mapName: input.mapName.trim(),
      rounds,
    },
  };
}

/** Kills and deaths per character from the replay's death events. Assists and everything else stay
 * null, since the replay does not give them here. `names` maps a character GUID to the name typed
 * for that player. A player with no name is left out, never guessed. */
export function scoreLinesFromReplay(
  preview: ReplayPreview,
  names: Record<number, string>,
): { line: number; player: string; kills: number; deaths: number; guid: number }[] {
  const rows: { line: number; player: string; kills: number; deaths: number; guid: number }[] = [];
  let line = 1;
  for (const p of preview.players) {
    const name = (names[p.characterGuid] ?? "").trim();
    if (!name) continue;
    rows.push({
      line: line++,
      player: name,
      kills: preview.deaths.filter((d) => d.killerGuid === p.characterGuid && d.victimGuid !== p.characterGuid).length,
      deaths: preview.deaths.filter((d) => d.victimGuid === p.characterGuid).length,
      guid: p.characterGuid,
    });
  }
  return rows;
}

/** Deaths that have happened by timeMs, each with the victim's last known position before the death. */
export function deathMarkersAt(
  preview: ReplayPreview,
  timeMs: number,
): { guid: number; x: number; y: number; timeMs: number }[] {
  const out: { guid: number; x: number; y: number; timeMs: number }[] = [];
  for (const d of preview.deaths) {
    if (d.timeMs > timeMs) continue;
    const track = preview.tracks[String(d.victimGuid)] ?? [];
    const last = positionAt(track, d.timeMs, Number.POSITIVE_INFINITY);
    if (last) out.push({ guid: d.victimGuid, x: last.x, y: last.y, timeMs: d.timeMs });
  }
  return out;
}

/** Plant times in order, for the timeline. Planter and site are not in the reader output. */
export function plantsInOrder(preview: ReplayPreview): number[] {
  return [...preview.plantsMs].sort((a, b) => a - b);
}
