// Replay import: read a .vrf, check the rounds, then save the confirmed match. Nothing is saved
// until every round has an outcome and the person presses Save.
import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Outcome, SessionKind } from "../../services/matchApi";
import { buildImportDraft, defaultPlayedOn, deathMarkersAt, plantsInOrder, positionsAt, roundWindows, type ImportProblem, type ReplayPreview } from "./model";
import { commitReplayScoreboard, saveReplayImport } from "./saveImport";
import { scoreLinesFromReplay } from "./model";
import { scoreboardApi, type PlayerMatch } from "../../services/scoreboardApi";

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

const field = { display: "flex", flexDirection: "column" as const, gap: 4, marginBottom: 10, maxWidth: 360 };
const row = { display: "flex", gap: 8, alignItems: "center", marginBottom: 12, flexWrap: "wrap" as const };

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
  const [playing, setPlaying] = useState(false);
  const [speed, setSpeed] = useState(1);
  const [problems, setProblems] = useState<ImportProblem[]>([]);
  const [saved, setSaved] = useState<string | null>(null);
  const [names, setNames] = useState<Record<number, string>>({});
  // Agent and team are picked by the person. Nothing is worked out from the replay yet.
  const [agents, setAgents] = useState<Record<number, string>>({});
  const [teams, setTeams] = useState<Record<number, "A" | "B" | "">>({});
  const [matches, setMatches] = useState<Record<number, PlayerMatch | undefined>>({});
  const [playerIds, setPlayerIds] = useState<Record<number, string | undefined>>({});

  const windows = useMemo(() => (preview ? roundWindows(preview) : []), [preview]);

  // Plays the replay at the chosen speed. Stops at the end.
  useEffect(() => {
    if (!playing || !preview) return;
    const id = window.setInterval(() => {
      setPlayMs((t) => {
        const next = t + 100 * speed;
        if (next >= preview.durationMs) {
          setPlaying(false);
          return preview.durationMs;
        }
        return next;
      });
    }, 100);
    return () => window.clearInterval(id);
  }, [playing, speed, preview]);
  const frame = preview ? positionsAt(preview, playMs) : {};
  const bounds = useMemo(() => trackBounds(preview), [preview]);
  const trails = useMemo(() => {
    if (!preview) return [];
    // Cut a trail where time jumps (a gap of more than 1.5 s), where it crosses a round start, or where
    // the position jumps far in one step (a respawn or teleport). Otherwise straight lines cross the map.
    const roundStarts = preview.roundStartsMs;
    const span = Math.max(bounds.maxX - bounds.minX, bounds.maxY - bounds.minY) || 1;
    const out: { key: string; points: string }[] = [];
    for (const [key, track] of Object.entries(preview.tracks)) {
      let current: string[] = [];
      let prev: { timeMs: number; x: number; y: number } | null = null;
      const flush = () => {
        if (current.length > 1) out.push({ key: `${key}-${out.length}`, points: current.join(" ") });
        current = [];
      };
      for (const s of track) {
        const breaks =
          prev !== null &&
          (s.timeMs - prev.timeMs > 1500 ||
            Math.hypot(s.x - prev.x, s.y - prev.y) > span * 0.15 ||
            roundStarts.some((r) => prev !== null && r > prev.timeMs && r <= s.timeMs));
        if (breaks) flush();
        current.push(`${scale(s.x, bounds.minX, bounds.maxX).toFixed(2)},${scale(s.y, bounds.minY, bounds.maxY).toFixed(2)}`);
        prev = { timeMs: s.timeMs, x: s.x, y: s.y };
      }
      flush();
    }
    return out;
  }, [preview, bounds]);

  async function choose() {
    const picked = await invoke<string | null>("replay_pick_file");
    if (picked) setPath(picked);
  }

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

  async function matchPlayers() {
    if (!preview) return;
    const entries = preview.players.map((p) => ({ guid: p.characterGuid, name: (names[p.characterGuid] ?? "").trim() }));
    const named = entries.filter((e) => e.name);
    const results = await scoreboardApi.match(named.map((e) => e.name));
    const nextMatches: Record<number, PlayerMatch | undefined> = {};
    const nextIds: Record<number, string | undefined> = {};
    named.forEach((e, i) => {
      const r = results[i];
      nextMatches[e.guid] = r;
      // Only a single, exact roster match is used. Ambiguous or unmatched players are chosen by hand.
      if (r && r.status === "matched") nextIds[e.guid] = r.playerId;
    });
    setMatches(nextMatches);
    setPlayerIds(nextIds);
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
    const rows = scoreLinesFromReplay(preview, names);
    const allMatched = rows.length > 0 && rows.every((r) => playerIds[r.guid]);
    if (allMatched) {
      const report = await commitReplayScoreboard(done.mapId, rows, playerIds);
      setSaved(`Saved ${done.roundsRecorded} rounds and ${report.added + report.updated} player lines to matches.`);
    } else {
      setSaved(`Saved ${done.roundsRecorded} rounds to matches. Player stats were not saved: match every named player to the roster first.`);
    }
  }

  return (
    <section aria-label="Replay import">
      <h2>Import a replay</h2>
      <p>Replays stay on this PC. Read one, check the rounds, then save.</p>
      <div style={row}>
        <span>{path || "No replay chosen"}</span>
        <button type="button" onClick={choose} disabled={reading}>Choose replay</button>
        <button type="button" onClick={read} disabled={reading || !path.trim()}>
          {reading ? "Reading..." : "Read replay"}
        </button>
      </div>
      {readError && <p role="alert">{readError}</p>}

      {preview && (
        <>
          <h3>Match details</h3>
          <label style={field}>
            Session name
            <input value={sessionName} onChange={(e) => setSessionName(e.target.value)} />
          </label>
          <label style={field}>
            Opponent
            <input value={opponent} onChange={(e) => setOpponent(e.target.value)} />
          </label>
          <label style={field}>
            Kind
            <select value={kind} onChange={(e) => setKind(e.target.value as SessionKind)}>
              <option value="scrim">Scrim</option>
              <option value="official">Official</option>
              <option value="ranked">Ranked</option>
              <option value="other">Other</option>
            </select>
          </label>
          <label style={field}>
            Date played (defaults to today)
            <input type="date" value={playedOn} onChange={(e) => setPlayedOn(e.target.value)} />
          </label>
          <label style={field}>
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

          <h3>Players</h3>
          <p>Name each player, then match them to the roster. Kills and deaths are saved only for matched players.</p>
          <ul>
            {preview.players.map((p) => (
              <li key={p.characterGuid}>
                Character {p.characterGuid}{" "}
                <input
                  aria-label={`Name for character ${p.characterGuid}`}
                  value={names[p.characterGuid] ?? ""}
                  onChange={(e) => setNames({ ...names, [p.characterGuid]: e.target.value })}
                />{" "}
                <input
                  aria-label={`Agent for character ${p.characterGuid}`}
                  placeholder="Agent"
                  value={agents[p.characterGuid] ?? ""}
                  onChange={(e) => setAgents({ ...agents, [p.characterGuid]: e.target.value })}
                />{" "}
                <select
                  aria-label={`Team for character ${p.characterGuid}`}
                  value={teams[p.characterGuid] ?? ""}
                  onChange={(e) => setTeams({ ...teams, [p.characterGuid]: e.target.value as "A" | "B" | "" })}
                >
                  <option value="">Team not set</option>
                  <option value="A">Team A</option>
                  <option value="B">Team B</option>
                </select>{" "}
                {matches[p.characterGuid]?.status === "matched" && "matched"}
                {matches[p.characterGuid]?.status === "ambiguous" && "ambiguous, choose in the roster"}
                {matches[p.characterGuid]?.status === "unmatched" && "not on the roster"}
              </li>
            ))}
          </ul>
          <button type="button" onClick={matchPlayers}>Match to roster</button>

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
          <div style={row}>
            <button type="button" onClick={() => setPlaying(!playing)}>{playing ? "Pause" : "Play"}</button>
            <label style={{ ...field, marginBottom: 0 }}>
              Speed
              <select value={speed} onChange={(e) => setSpeed(Number(e.target.value))}>
                <option value={0.5}>0.5x</option>
                <option value={1}>1x</option>
                <option value={2}>2x</option>
                <option value={4}>4x</option>
              </select>
            </label>
            {windows.map((w) => (
              <button key={w.roundNo} type="button" onClick={() => { setPlayMs(w.startMs); setPlaying(false); }}>
                Round {w.roundNo}
              </button>
            ))}
            {preview && plantsInOrder(preview).map((t, i) => (
              <button key={`plant-${t}`} type="button" onClick={() => { setPlayMs(t); setPlaying(false); }}>
                Spike plant {i + 1} at {(t / 1000).toFixed(1)} s
              </button>
            ))}
          </div>
          <p>{(playMs / 1000).toFixed(1)} s, {Object.keys(frame).length} players visible</p>
          <svg viewBox="0 0 100 100" width={360} height={360} role="img" aria-label="Player positions" style={{ background: "#0c0e12", border: "1px solid #2a2f3a", borderRadius: 6 }}>
            {/* Background layer: every recorded position as a faint trail. No map art or calibration. */}
            <g opacity={0.18} fill="none" stroke="#8a93a6" strokeWidth={0.4}>
              {trails.map((t) => (
                <polyline key={t.key} points={t.points} />
              ))}
            </g>
            {/* Deaths so far, at the victim's last known position. */}
            {deathMarkersAt(preview, playMs).map((d, i) => (
              <g key={`death-${i}`} stroke="#ff5b5b" strokeWidth={0.8}>
                <line x1={scale(d.x, bounds.minX, bounds.maxX) - 1.5} y1={scale(d.y, bounds.minY, bounds.maxY) - 1.5} x2={scale(d.x, bounds.minX, bounds.maxX) + 1.5} y2={scale(d.y, bounds.minY, bounds.maxY) + 1.5} />
                <line x1={scale(d.x, bounds.minX, bounds.maxX) + 1.5} y1={scale(d.y, bounds.minY, bounds.maxY) - 1.5} x2={scale(d.x, bounds.minX, bounds.maxX) - 1.5} y2={scale(d.y, bounds.minY, bounds.maxY) + 1.5} />
              </g>
            ))}
            {/* Players now. Colour and label come from the team and agent the person picks. */}
            {Object.entries(frame).map(([guid, s]) => {
              const g = Number(guid);
              const cx = scale(s.x, bounds.minX, bounds.maxX);
              const cy = scale(s.y, bounds.minY, bounds.maxY);
              const fill = teams[g] === "A" ? "#5b9bff" : teams[g] === "B" ? "#ffb25b" : "#e8eaed";
              return (
                <g key={guid}>
                  <circle cx={cx} cy={cy} r={1.6} fill={fill} />
                  {agents[g] && <text x={cx + 2} y={cy - 2} fontSize={3} fill="#e8eaed">{agents[g]}</text>}
                </g>
              );
            })}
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
