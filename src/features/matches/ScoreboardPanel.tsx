import { useEffect, useState } from "react";
import { scoreboardApi, type BatchRow, type CommitReport, type Conflict, type Field, type PlayerMatch, type Preview, type ResolvedLine, type ScoreLine, type StatView } from "../../services/scoreboardApi";
import { rosterApi } from "../../services/rosterApi";
import { Select } from "../../ui/controls";
import { Button } from "../../ui/Button";
import { ConfirmDelete, type PendingDelete } from "../../ui/ConfirmDelete";

const FIELD_OPTIONS: { value: Field | ""; label: string }[] = [
  { value: "", label: "ignore column" },
  { value: "kills", label: "Kills" },
  { value: "deaths", label: "Deaths" },
  { value: "assists", label: "Assists" },
  { value: "roundsPlayed", label: "Rounds" },
  { value: "damage", label: "Damage" },
  { value: "combatScore", label: "ACS" },
  { value: "kastRounds", label: "KAST rounds" },
  { value: "firstKills", label: "First kills" },
  { value: "firstDeaths", label: "First deaths" },
  { value: "kastPercent", label: "KAST %" },
];

const pct = (v: number | null) => (v === null ? "unknown" : `${Math.round(v * 100)}%`);
const num = (v: number | null) => (v === null ? "unknown" : String(v));

/** A paste the import accepts: a header row, then one player per line. */
const PASTE_EXAMPLE = "Player,K,D,A,ACS,Rounds\nAlpha,12,8,4,260,14\nBravo,7,11,2,180,14";

/**
 * Scoreboard import for one map: paste or CSV, preview (writes nothing), map columns, match names
 * to the roster, optional imported score, commit with conflict review, stored totals and undo.
 * Blank cells stay unknown, and a typed 0 stays zero.
 */
export function ScoreboardPanel({
  mapId,
  recorded,
  completed,
  onChanged,
}: {
  mapId: string;
  recorded: [number, number];
  completed: boolean;
  onChanged: () => void;
}) {
  const [text, setText] = useState("");
  const [overrides, setOverrides] = useState<Record<string, Field | "">>({});
  const [preview, setPreview] = useState<Preview | null>(null);
  const [matches, setMatches] = useState<PlayerMatch[]>([]);
  const [choice, setChoice] = useState<Record<number, string>>({});
  const [remember, setRemember] = useState<Record<number, boolean>>({});
  const [players, setPlayers] = useState<{ id: string; displayName: string }[]>([]);
  const [importedScore, setImportedScore] = useState<[string, string]>(["", ""]);
  const [report, setReport] = useState<CommitReport | null>(null);
  const [conflicts, setConflicts] = useState<Conflict[]>([]);
  const [stats, setStats] = useState<StatView[]>([]);
  const [batches, setBatches] = useState<BatchRow[]>([]);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const playerName = (id: string) => players.find((p) => p.id === id)?.displayName ?? id;

  const refresh = async () => {
    const [s, b] = await Promise.all([scoreboardApi.stats(mapId), scoreboardApi.batches(mapId)]);
    setStats(s);
    setBatches(b);
  };

  useEffect(() => {
    void refresh().catch((e: unknown) => setError(errText(e)));
    void rosterApi.listPlayers().then(setPlayers).catch(() => setPlayers([]));
    // refresh reads this map's stored totals; the map changes only through this panel and its parent.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mapId]);

  const readScreenshot = async () => {
    setError(null);
    try {
      const read = await scoreboardApi.readScreenshot();
      if (!read) return;
      setText(read.text);
      await runPreview(overrides, read.text);
      const parts = ["Read the screenshot on this PC. Nothing is saved until you commit."];
      if (read.headerNotes.length > 0) parts.push(`Columns: ${read.headerNotes.join("; ")}.`);
      if (read.uncertain.length > 0) {
        parts.push(
          `Check ${read.uncertain.length} uncertain cell${read.uncertain.length === 1 ? "" : "s"}: ${read.uncertain
            .map((u) => `row ${u.line + 1}, column ${u.column + 1} "${u.text}" (${u.reason})`)
            .join("; ")}.`,
        );
      }
      setMessage(parts.join(" "));
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const runPreview = async (ov: Record<string, Field | "">, source: string = text) => {
    setError(null);
    setMessage(null);
    setReport(null);
    setConflicts([]);
    try {
      const list: [string, Field | null][] = Object.entries(ov).map(([h, f]) => [h, f === "" ? null : f]);
      const p = await scoreboardApi.preview(source, list.length ? list : null);
      setPreview(p);
      const names = p.lines.map((l) => l.player);
      const m = names.length ? await scoreboardApi.match(names) : [];
      setMatches(m);
      const next: Record<number, string> = {};
      m.forEach((x, i) => {
        if (x.status === "matched") next[i] = x.playerId;
        else if (x.status === "ambiguous") next[i] = x.playerIds[0] ?? "";
      });
      setChoice(next);
    } catch (e: unknown) {
      setPreview(null);
      setError(errText(e));
    }
  };

  const setMapping = (header: string, value: Field | "") => {
    const next = { ...overrides, [header]: value };
    setOverrides(next);
    void runPreview(next);
  };

  const resolvedLines = (): ResolvedLine[] => {
    if (!preview) return [];
    const out: ResolvedLine[] = [];
    preview.lines.forEach((line, i) => {
      const playerId = choice[i];
      if (playerId) out.push({ playerId, line });
    });
    return out;
  };

  const skipped = preview ? preview.lines.length - resolvedLines().length : 0;

  const commit = async (accept: boolean) => {
    setError(null);
    setMessage(null);
    try {
      // Remember any name the coach matched by hand, so next time it matches on its own.
      for (let i = 0; i < (preview?.lines.length ?? 0); i++) {
        const m = matches[i];
        const chosen = choice[i];
        if (remember[i] && chosen && m && m.status !== "matched") {
          await scoreboardApi.aliasAdd(preview!.lines[i]!.player, chosen);
        }
      }
      const r = await scoreboardApi.commit(mapId, resolvedLines(), accept);
      setReport(r);
      setConflicts(r.conflicts);
      if (r.alreadyImported) setMessage("This paste is already imported. Nothing was added.");
      else if (r.conflicts.length > 0 && !accept) setMessage("Some values were corrected by hand. Nothing was written yet. Review them below.");
      else if (r.batchId) setMessage(`Imported: ${r.added} added, ${r.updated} updated, ${r.unchanged} unchanged.`);
      else setMessage("Nothing changed: these values are already stored.");
      if (r.batchId) {
        setText("");
        setPreview(null);
        setMatches([]);
        onChanged();
      }
      await refresh();
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const [editing, setEditing] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<PendingDelete | null>(null);

  const askDeleteRow = (s: StatView) =>
    setConfirmDelete({
      title: `Delete ${s.player}'s row for this map?`,
      lines: [
        "Only this player's kills, deaths, assists and other stats for this map go.",
        "The other players and maps stay. Undoing an earlier import can bring the row back.",
      ],
      blocked: null,
      confirmLabel: "Delete row",
      run: async () => {
        await scoreboardApi.deleteRow(mapId, s.playerId);
        await refresh();
        onChanged();
      },
    });

  const askClearMap = () =>
    setConfirmDelete({
      title: "Clear this map's whole scoreboard?",
      lines: [
        "Every player's stats for this map go, and its imported batches with them.",
        "The map, its rounds and its overtime history stay. You can import the scoreboard again afterwards.",
        "This cannot be undone.",
      ],
      blocked: null,
      confirmLabel: "Clear scoreboard",
      run: async () => {
        await scoreboardApi.clearMap(mapId);
        await refresh();
        onChanged();
      },
    });
  const [editValues, setEditValues] = useState<[string, string, string]>(["", "", ""]);

  const startEdit = (s: StatView) => {
    setEditing(s.playerId);
    const asText = (v: number | null) => (v === null ? "" : String(v));
    setEditValues([asText(s.kills), asText(s.deaths), asText(s.assists)]);
  };

  /** Saves the coach's own K, D and A. A blank cell becomes unknown, and a typed 0 is a known zero. */
  const saveEdit = async (s: StatView) => {
    setError(null);
    const parse = (v: string): number | null => {
      const t = v.trim();
      if (t === "") return null;
      if (!/^\d+$/.test(t)) throw new Error(`'${t}' is not a whole number of zero or more`);
      return Number(t);
    };
    try {
      const line: ScoreLine = {
        line: 0,
        player: s.player,
        kills: parse(editValues[0]),
        deaths: parse(editValues[1]),
        assists: parse(editValues[2]),
        roundsPlayed: s.roundsPlayed,
        damage: s.damage,
        combatScore: s.combatScore,
        kastRounds: null,
        firstKills: null,
        firstDeaths: null,
        kastFraction: s.kastFraction,
      };
      await scoreboardApi.saveManual(mapId, s.playerId, line);
      setEditing(null);
      setMessage(`${s.player} corrected by hand. A later import will show any difference before replacing it.`);
      await refresh();
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const undo = async (id: string) => {
    setError(null);
    try {
      const [restored, kept] = await scoreboardApi.undo(id);
      setMessage(`Undone: ${restored} rows restored. ${kept} rows changed since were kept.`);
      await refresh();
      onChanged();
    } catch (e: unknown) {
      setError(errText(e));
    }
  };

  const downloadTemplate = async () => {
    const csv = await scoreboardApi.template();
    const url = URL.createObjectURL(new Blob([csv], { type: "text/csv" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "scoreboard-template.csv";
    a.click();
    URL.revokeObjectURL(url);
  };

  const imported: [number, number] | null =
    importedScore[0] !== "" && importedScore[1] !== "" ? [Number(importedScore[0]), Number(importedScore[1])] : null;
  const [warning, setWarning] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    void scoreboardApi.totalsCheck(recorded, imported).then((w) => live && setWarning(w));
    return () => {
      live = false;
    };
    // imported is recomputed each render from importedScore; key on its values.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [importedScore[0], importedScore[1], recorded[0], recorded[1]]);

  // Keyboard grid: rows of player name then the stat columns. It builds tab-separated text and goes
  // through the same preview as the paste box, so both validate identically.
  const GRID_HEADERS = ["Player", "Kills", "Deaths", "Assists", "Rounds", "Damage", "ACS", "KAST rounds", "First kills", "First deaths", "KAST"];
  const blankRow = () => GRID_HEADERS.map(() => "");
  const [grid, setGrid] = useState<string[][]>(() => Array.from({ length: 5 }, blankRow));
  const [showGrid, setShowGrid] = useState(false);

  const setCell = (r: number, c: number, v: string) =>
    setGrid((g) => g.map((row, i) => (i === r ? row.map((cell, j) => (j === c ? v : cell)) : row)));

  const focusCell = (r: number, c: number) => document.getElementById(`sb-cell-${r}-${c}`)?.focus();

  /** Enter moves to the first cell of the next row (one player per row), Shift+Enter to the previous row.
   * The arrow keys move one cell. */
  const onCellKey = (e: React.KeyboardEvent<HTMLInputElement>, r: number, c: number) => {
    if (e.key === "Enter") {
      e.preventDefault();
      const next = e.shiftKey ? r - 1 : r + 1;
      if (next < 0) return;
      if (next >= grid.length) setGrid((g) => [...g, blankRow()]);
      setTimeout(() => focusCell(next, 0), 0);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      focusCell(e.key === "ArrowDown" ? r + 1 : r - 1, c);
    }
  };

  /** Multi-cell paste: tab-separated cells and line breaks fill the grid from the focused cell. */
  const onCellPaste = (e: React.ClipboardEvent<HTMLInputElement>, r: number, c: number) => {
    const raw = e.clipboardData.getData("text");
    if (!raw.includes("\t") && !raw.includes("\n")) return;
    e.preventDefault();
    const rows = raw.replace(/\r/g, "").split("\n").filter((l) => l.length > 0).map((l) => l.split("\t"));
    setGrid((g) => {
      const next = g.map((row) => [...row]);
      rows.forEach((cells, dr) => {
        const target = r + dr;
        while (next.length <= target) next.push(blankRow());
        cells.forEach((v, dc) => {
          const col = c + dc;
          if (col < GRID_HEADERS.length) next[target]![col] = v.trim();
        });
      });
      return next;
    });
  };

  const useGrid = () => {
    const filled = grid.filter((row) => row[0]!.trim() !== "");
    if (filled.length === 0) {
      setError("Type a player name in at least one row first.");
      return;
    }
    const built = [GRID_HEADERS.join("\t"), ...filled.map((row) => row.join("\t"))].join("\n");
    setText(built);
    void runPreview(overrides, built);
  };

  return (
    <section aria-label="Scoreboard" style={{ display: "flex", flexDirection: "column", gap: 10, borderTop: "1px solid #303641", paddingTop: 12 }}>
      <ConfirmDelete pending={confirmDelete} onClose={() => setConfirmDelete(null)} onError={(m) => setError(m)} />
      <div style={{ display: "flex", alignItems: "center", gap: 10, flexWrap: "wrap" }}>
        <strong>Scoreboard</strong>
        <label style={{ fontSize: 13 }}>
          <input type="checkbox" checked={completed} onChange={(e) => void scoreboardApi.setCompleted(mapId, e.target.checked).then(onChanged)} /> Map finished
        </label>
        <button type="button" onClick={() => void downloadTemplate()}>Download CSV template</button>
      </div>

      <div>
        <button type="button" aria-expanded={showGrid} onClick={() => setShowGrid(!showGrid)}>
          {showGrid ? "Hide keyboard grid" : "Enter with the keyboard grid"}
        </button>
      </div>
      {showGrid && (
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <span style={{ fontSize: 12, color: "#a0a7b4" }}>Enter moves to the next row's name, Shift+Enter to the previous row, arrows move one cell. Pasting tab-separated rows fills from the focused cell. Blank is unknown; a typed 0 is zero.</span>
          <div style={{ overflowX: "auto" }}>
            <table aria-label="Scoreboard grid" style={{ borderCollapse: "collapse", fontSize: 13 }}>
              <thead>
                <tr>{GRID_HEADERS.map((h) => <th key={h} align="left" style={{ padding: "0 4px" }}>{h}</th>)}</tr>
              </thead>
              <tbody>
                {grid.map((row, r) => (
                  <tr key={r}>
                    {row.map((cell, c) => (
                      <td key={c} style={{ padding: 1 }}>
                        <input
                          id={`sb-cell-${r}-${c}`}
                          aria-label={`${GRID_HEADERS[c]} row ${r + 1}`}
                          value={cell}
                          size={c === 0 ? 12 : 4}
                          inputMode={c === 0 ? "text" : "numeric"}
                          onChange={(e) => setCell(r, c, e.target.value)}
                          onKeyDown={(e) => onCellKey(e, r, c)}
                          onPaste={(e) => onCellPaste(e, r, c)}
                        />
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div>
            <button type="button" onClick={() => setGrid((g) => [...g, blankRow()])}>Add row</button>{" "}
            <button type="button" onClick={useGrid}>Preview grid</button>
          </div>
        </div>
      )}
      <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <span style={{ fontSize: 13, color: "#a0a7b4" }}>
          Paste one map's scoreboard here: a header row, then one row per player. Tab or comma separated.
        </span>
        <textarea aria-label="Scoreboard text" rows={5} value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      <details style={{ fontSize: 13, color: "#a0a7b4" }}>
        <summary style={{ cursor: "pointer" }}>What format does the paste need?</summary>
        <div style={{ display: "flex", flexDirection: "column", gap: 6, padding: "6px 0" }}>
          <span>The first line names the columns. Each later line is one player. Example:</span>
          <pre aria-label="Paste example" style={{ margin: 0, padding: 8, borderRadius: 6, background: "#1a1e26", color: "#e8eaed", overflowX: "auto" }}>
            {PASTE_EXAMPLE}
          </pre>
          <span>
            The player column can be Player or Name. Stat columns can be K or Kills, D or Deaths, A or Assists, ACS or Score,
            Rounds, Damage or DMG, FK, FD, and KAST (with a % sign, such as 72%). A blank cell means unknown. A typed 0 means zero.
            Columns with other names are kept in the paste but not imported; you can choose their stat in the preview.
          </span>
          <span>
            Want a starting file? <button type="button" onClick={() => void downloadTemplate()}>Download the CSV template</button>
          </span>
        </div>
      </details>
      <div>
        <Button variant="primary" disabled={!text.trim()} onClick={() => void runPreview(overrides)}>Preview</Button>{" "}
        <Button onClick={() => void readScreenshot()}>Read a screenshot (PNG)</Button>
      </div>
      <span style={{ fontSize: 12, color: "#a0a7b4" }}>
        Screenshot: choose a PNG of the scoreboard, up to 8 MB and 8192 pixels on each side. Reading uses Windows text recognition,
        so it works on Windows only. The text is put in the preview, where you check every cell before anything is saved.
        Screenshot reading has been tested on synthetic test images only, so check each number against the screen.
      </span>

      {preview && (
        <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
          <div style={{ fontSize: 13, color: "#a0a7b4" }}>
            {preview.lines.length} player lines ready, {preview.problems.length} problems. Nothing is written until you commit.
          </div>
          {preview.unmappedHeaders.length > 0 && (
            <div aria-label="Column mapping" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <span style={{ fontSize: 13, color: "#a0a7b4" }}>Choose a stat for each column the reader could not name.</span>
              <div style={{ display: "flex", gap: 12, flexWrap: "wrap" }}>
                {preview.unmappedHeaders.map((h) => (
                  <label key={h} style={{ display: "grid", gap: 4, fontSize: 13 }}>
                    <span>Column “{h}”</span>
                    <Select aria-label={`Map column ${h}`} value={overrides[h] ?? ""} onChange={(e) => setMapping(h, e.target.value as Field | "")}>
                      {FIELD_OPTIONS.map((o) => (
                        <option key={o.value} value={o.value}>{o.label}</option>
                      ))}
                    </Select>
                  </label>
                ))}
              </div>
            </div>
          )}
          {preview.problems.length > 0 && (
            <ul aria-label="Problems" style={{ color: "#f0c674", fontSize: 13, margin: 0 }}>
              {preview.problems.map((p, i) => (
                <li key={i}>Line {p.line}{p.column ? ` (${p.column})` : ""}: {p.message}</li>
              ))}
            </ul>
          )}
          {preview.lines.length > 0 && (
            <table aria-label="Matched lines" style={{ fontSize: 13, borderCollapse: "collapse" }}>
              <thead>
                <tr><th align="left">Name in paste</th><th align="left">Roster player</th><th align="left">Remember</th></tr>
              </thead>
              <tbody>
                {preview.lines.map((l, i) => {
                  const m = matches[i];
                  return (
                    <tr key={i}>
                      <td>{l.player}</td>
                      <td>
                        {m?.status === "matched" && m.via === "name" && <span>{playerName(m.playerId)} (name)</span>}
                        {m?.status === "matched" && m.via === "alias" && <span>{playerName(m.playerId)} (saved name)</span>}
                        {(m?.status === "ambiguous" || m?.status === "unmatched" || !m) && (
                          <Select aria-label={`Player for ${l.player}`} value={choice[i] ?? ""} onChange={(e) => {
                                setChoice({ ...choice, [i]: e.target.value });
                                // A name the coach matches by hand is remembered unless they untick it.
                                if (e.target.value) setRemember({ ...remember, [i]: true });
                              }}>
                            <option value="">skip this line</option>
                            {(m?.status === "ambiguous" ? m.playerIds : players.map((p) => p.id)).map((id) => (
                              <option key={id} value={id}>{playerName(id)}</option>
                            ))}
                          </Select>
                        )}
                      </td>
                      <td>
                        {(m?.status === "ambiguous" || m?.status === "unmatched") && (
                          <label><input type="checkbox" checked={!!remember[i]} onChange={(e) => setRemember({ ...remember, [i]: e.target.checked })} /> save this name</label>
                        )}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", fontSize: 13 }}>
            <span>Imported map score</span>
            <input aria-label="Imported ours" inputMode="numeric" size={3} value={importedScore[0]} onChange={(e) => setImportedScore([e.target.value, importedScore[1]])} />
            <span>–</span>
            <input aria-label="Imported theirs" inputMode="numeric" size={3} value={importedScore[1]} onChange={(e) => setImportedScore([importedScore[0], e.target.value])} />
            {warning && <span role="status" style={{ color: "#f0c674" }}>{warning}</span>}
          </div>
          {skipped > 0 && <div style={{ fontSize: 13, color: "#a0a7b4" }}>{skipped} line(s) skipped and not imported.</div>}
          <div>
            <button type="button" disabled={resolvedLines().length === 0} onClick={() => void commit(false)}>
              Commit scoreboard
            </button>
          </div>
        </div>
      )}

      {report && report.conflicts.length > 0 && !report.batchId && (
        <div role="alert" style={{ fontSize: 13 }}>
          <strong>Hand corrections would be replaced:</strong>
          <ul style={{ margin: "4px 0" }}>
            {conflicts.map((c, i) => (
              <li key={i}>{playerName(c.playerId)} · {c.field}: stored {c.current ?? "unknown"}, paste says {c.incoming}</li>
            ))}
          </ul>
          <button type="button" onClick={() => void commit(true)}>Replace these with the pasted values</button>{" "}
          <button type="button" onClick={() => { setReport(null); setConflicts([]); setMessage("Kept your corrections. Nothing was changed."); }}>Keep my corrections</button>
        </div>
      )}

      {message && <p role="status" style={{ margin: 0, fontSize: 13 }}>{message}</p>}
      {error && <p role="alert" style={{ margin: 0, color: "#f0a5a5", fontSize: 13 }}>{error}</p>}

      {stats.length > 0 && (
        <div style={{ overflowX: "auto", maxWidth: "100%" }}>
        <table aria-label="Stored totals" style={{ fontSize: 13, borderCollapse: "collapse" }}>
          <thead>
            <tr>
              <th align="left">Player</th><th>K</th><th>D</th><th>A</th><th>Rounds</th><th>Damage</th><th>ACS</th><th>KAST</th><th align="left">From</th>
            </tr>
          </thead>
          <tbody>
            {stats.map((s) => (
              <tr key={s.playerId}>
                <td>{s.player}</td>
                {editing === s.playerId ? (
                  <>
                    <td align="center"><input aria-label={`Kills for ${s.player}`} inputMode="numeric" size={3} value={editValues[0]} onChange={(e) => setEditValues([e.target.value, editValues[1], editValues[2]])} /></td>
                    <td align="center"><input aria-label={`Deaths for ${s.player}`} inputMode="numeric" size={3} value={editValues[1]} onChange={(e) => setEditValues([editValues[0], e.target.value, editValues[2]])} /></td>
                    <td align="center"><input aria-label={`Assists for ${s.player}`} inputMode="numeric" size={3} value={editValues[2]} onChange={(e) => setEditValues([editValues[0], editValues[1], e.target.value])} /></td>
                  </>
                ) : (
                  <>
                    <td align="center">{num(s.kills)}</td>
                    <td align="center">{num(s.deaths)}</td>
                    <td align="center">{num(s.assists)}</td>
                  </>
                )}
                <td align="center">{num(s.roundsPlayed)}</td>
                <td align="center">{num(s.damage)}</td>
                <td align="center">{num(s.combatScore)}</td>
                <td align="center">{pct(s.kastFraction)}</td>
                <td>
                  {s.manual ? "corrected by hand" : s.source}{" "}
                  {editing === s.playerId ? (
                    <>
                      <button type="button" onClick={() => void saveEdit(s)}>Save correction</button>{" "}
                      <button type="button" onClick={() => setEditing(null)}>Cancel</button>
                    </>
                  ) : (
                    <button type="button" onClick={() => startEdit(s)}>Correct kills, deaths, assists</button>
                  )}{" "}
                  {editing !== s.playerId && <button type="button" onClick={() => askDeleteRow(s)}>Delete row</button>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        </div>
      )}

      {stats.length > 0 && (
        <div>
          <button type="button" onClick={askClearMap}>Clear this map's scoreboard</button>
        </div>
      )}

      {batches.length > 0 && (
        <div style={{ fontSize: 13, display: "flex", flexDirection: "column", gap: 4 }}>
          <span style={{ color: "#a0a7b4" }}>Imported batches</span>
          {batches.map((b) => (
            <div key={b.id} style={{ display: "flex", gap: 8, alignItems: "center" }}>
              <span>{new Date(b.importedAtMs).toLocaleString()} · {b.source}</span>
              <button type="button" onClick={() => void undo(b.id)}>Undo this batch</button>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function errText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return "That did not work. Nothing changed.";
}
