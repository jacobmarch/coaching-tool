// Replay import: read a .vrf, check the rounds, then save the confirmed match. Nothing is saved
// until every round has an outcome and the person presses Save.
import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Outcome, SessionKind } from "../../services/matchApi";
import { buildImportDraft, defaultPlayedOn, positionsAt, roundWindows, type ImportProblem, type ReplayPreview } from "./model";
import { saveReplayImport } from "./saveImport";

const PROBLEM_TEXT: Record<ImportProblem, string> = {
  name_required: "Give the session a name.",
  opponent_required: "Enter the opponent.",
  bad_date: "Use a date as YYYY-MM-DD.",
  map_required: "Enter the map name.",
  rounds_unresolved: "Pick a result for every round before saving.",
};

function trackBounds(preview: ReplayPreview | null) {
  const b = { minX: 0, maxX: 1, minY: 0, maxY: 1 };
  if (!preview) return b;
  let first = true;
  for (const track of Object.values(preview.tracks)) {
    for (const s of track) {
      if (first) {
        b.minX = b.maxX = s.x;
        b.minY = b.maxY = s.y;
        first = false;
      }
      b.minX = Math.min(b.minX, s.x);
      b.maxX = Math.max(b.maxX, s.x);
      b.minY = Math.min(b.minY, s.y);
      b.maxY = Math.max(b.maxY, s.y);
    }
  }
  return b;
}

/** Maps a raw coordinate into 0..100 across the replay's own bounds. Not a map calibration. */
function scale(v: number, min: number, max: number): number {
  return max === min ? 50 : 5 + ((v - min) / (max - min)) * 90;
}

export function ReplayImportPanel() {
  const [path, setPath] = useState("");
  const [preview, setPreview] = useState<ReplayPreview | null>(null);
  const [readError, setReadError] = useState<string | null>(null);
  const [reading, setReading] = useState(false);
  const [sessionName, setSessionName] = useState("");
  const [opponent, setOpponent] = useState("");
  const [kind, setKind] = useState<SessionKind>("scrim");
  const [playedOn, setPlayedOn] = useState(() => defaultPlayedOn(new Date()));
  const [mapName, setMapName] = useState("");
  const [outcomes, setOutcomes] = useState<Record<number, Outcome | null>>({});
  const [playMs, setPlayMs] = useState(0);
  const [problems, setProblems] = useState<ImportProblem[]>([]);
  const [saved, setSaved] = useState<string | null>(null);

  const windows = useMemo(() => (preview ? roundWindows(preview) : []), [preview]);
  const frame = preview ? positionsAt(preview, playMs) : {};
  const bounds = useMemo(() => trackBounds(preview), [preview]);

  async function read() {
    setReading(true);
    setReadError(null);
    setSaved(null);
    try {
      const result = await invoke<ReplayPreview>("replay_preview", { path: path.trim() });
      setPreview(result);
      setMapName(result.mapName ?? "");
      setPlayMs(0);
      setOutcomes({});
    } catch (error) {
      setPreview(null);
      setReadError(String(error));
    } finally {
      setReading(false);
    }
  }

  async function save() {
    if (!preview) return;
    const result = buildImportDraft(preview, { sessionName, opponent, kind, playedOn, mapName, outcomes });
    if ("problems" in result) {
      setProblems(result.problems);
      return;
    }
    setProblems([]);
    const done = await saveReplayImport(result.draft);
    setSaved(`Saved ${done.roundsRecorded} rounds to matches.`);
  }

  return (
    <section aria-label="Replay import">
      <h2>Import a replay</h2>
      <p>Replays stay on this PC. Read one, check the rounds, then save.</p>
      <label>
        Replay file path
        <input value={path} onChange={(e) => setPath(e.target.value)} placeholder="C:\path\to\replay.vrf" />
      </label>
      <button type="button" onClick={read} disabled={reading || !path.trim()}>
        {reading ? "Reading..." : "Read replay"}
      </button>
      {readError && <p role="alert">{readError}</p>}

      {preview && (
        <>
          <h3>Match details</h3>
          <label>
            Session name
            <input value={sessionName} onChange={(e) => setSessionName(e.target.value)} />
          </label>
          <label>
            Opponent
            <input value={opponent} onChange={(e) => setOpponent(e.target.value)} />
          </label>
          <label>
            Kind
            <select value={kind} onChange={(e) => setKind(e.target.value as SessionKind)}>
              <option value="scrim">Scrim</option>
              <option value="official">Official</option>
              <option value="ranked">Ranked</option>
              <option value="other">Other</option>
            </select>
          </label>
          <label>
            Date played (defaults to today)
            <input type="date" value={playedOn} onChange={(e) => setPlayedOn(e.target.value)} />
          </label>
          <label>
            Map
            <input value={mapName} onChange={(e) => setMapName(e.target.value)} placeholder="Not in the replay yet" />
          </label>

          <h3>Rounds</h3>
          <p>The replay does not say who won each round. Pick the result for each round.</p>
          <ol>
            {windows.map((w) => (
              <li key={w.roundNo}>
                Round {w.roundNo}{" "}
                <select
                  aria-label={`Result for round ${w.roundNo}`}
                  value={outcomes[w.roundNo] ?? ""}
                  onChange={(e) =>
                    setOutcomes({ ...outcomes, [w.roundNo]: (e.target.value || null) as Outcome | null })
                  }
                >
                  <option value="">Not set</option>
                  <option value="win">Won</option>
                  <option value="loss">Lost</option>
                </select>
              </li>
            ))}
          </ol>

          <h3>Map playback</h3>
          <p>Positions are raw game coordinates, not calibrated to a map image.</p>
          <input
            type="range"
            aria-label="Replay time"
            min={0}
            max={preview.durationMs}
            value={playMs}
            onChange={(e) => setPlayMs(Number(e.target.value))}
          />
          <p>{(playMs / 1000).toFixed(1)} s, {Object.keys(frame).length} players visible</p>
          <svg viewBox="0 0 100 100" width={300} height={300} role="img" aria-label="Player positions">
            {Object.entries(frame).map(([guid, s]) => (
              <circle key={guid} cx={scale(s.x, bounds.minX, bounds.maxX)} cy={scale(s.y, bounds.minY, bounds.maxY)} r={1.5} />
            ))}
          </svg>

          <button type="button" onClick={save}>Save match</button>
          {problems.map((p) => (
            <p role="alert" key={p}>{PROBLEM_TEXT[p]}</p>
          ))}
          {saved && <p role="status">{saved}</p>}
        </>
      )}
    </section>
  );
}
