import { useEffect, useState } from "react";
import { Button } from "../../ui/Button";
import { strategyApi } from "../../services/strategyApi";

type StrategySummary = Awaited<ReturnType<typeof strategyApi.list>>[number];
import {
  analyticsApi,
  formatRate,
  formatRatio,
  groupLabel,
  type AnalyticsFilter,
  type AnalyticsSummary,
  type Bucket,
  type GroupRef,
  type WinLossReport,
} from "../../services/analyticsApi";
import { DateField, Select } from "../../ui/controls";

const field = { font: "inherit", padding: "6px 10px", minHeight: 34, boxSizing: "border-box", fontSize: 14, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 } as const;
const muted = { color: "#a0a7b4", fontSize: 12 } as const;
const cell = { padding: "4px 8px", borderBottom: "1px solid #303641", textAlign: "left" as const, verticalAlign: "top" as const };

function errorText(e: unknown): string {
  if (e && typeof e === "object" && "message" in e) return String((e as { message: unknown }).message);
  return "The analytics query failed. Nothing was changed.";
}

/** Each figure is a row with its denominator, plus a drill-down that lists the records behind it. */
type GroupBy = "version" | "map" | "team" | "composition";

export function AnalyticsScreen() {
  const [strategies, setStrategies] = useState<StrategySummary[]>([]);
  const [strategyId, setStrategyId] = useState("");
  const [mapName, setMapName] = useState("");
  const [kind, setKind] = useState("");
  const [from, setFrom] = useState("");
  const [to, setTo] = useState("");
  const [lastMaps, setLastMaps] = useState("");
  const [summary, setSummary] = useState<AnalyticsSummary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [drill, setDrill] = useState<{ label: string; ids: string[] } | null>(null);
  const [groupBy, setGroupBy] = useState<GroupBy>("version");

  useEffect(() => {
    strategyApi.list().then(setStrategies).catch(() => setStrategies([]));
  }, []);

  const filter = (): AnalyticsFilter => ({
    strategyId: strategyId || null,
    mapName: mapName.trim() || null,
    matchKind: (kind || null) as NonNullable<AnalyticsFilter["matchKind"]> | null,
    playedFrom: from || null,
    playedTo: to || null,
    lastMaps: lastMaps ? Number(lastMaps) : null,
  });

  const run = async () => {
    setLoading(true);
    setDrill(null);
    try {
      setSummary(await analyticsApi.summary(filter()));
      setError(null);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void run();
    // Run once on open; later changes run when the coach presses Apply.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const showRecords = async (label: string, bucket: Bucket, group?: GroupRef) => {
    try {
      setDrill({ label, ids: await analyticsApi.drill(filter(), bucket, group) });
    } catch (e) {
      setError(errorText(e));
    }
  };

  const showRateRecords = async (label: string, playerId: string | null) => {
    try {
      setDrill({ label, ids: await analyticsApi.rateRecords({ ...filter(), playerId }) });
    } catch (e) {
      setError(errorText(e));
    }
  };

  /** A group row. Its wins and losses drill into the same records as the group's figures. */
  const winRow = (label: string, r: WinLossReport, group: GroupRef | null) => (
    <tr key={label}>
      <td style={cell}>{label}</td>
      <td style={cell}>{formatRatio(r.rawWinRate)}</td>
      <td style={cell}>{formatRatio(r.keptWinRate)}</td>
      <td style={cell}>{r.flagged}</td>
      <td style={cell}>{formatRatio(r.friendlyHeroShareOfWins)}</td>
      <td style={cell}>{r.executionMistakes}</td>
      <td style={cell}>{r.unfinished} unfinished, {r.unreviewed} unreviewed</td>
      <td style={cell}>
        {group && (
          <span style={{ display: "inline-flex", gap: 4 }}>
            <Button onClick={() => showRecords(`${label}: wins`, "rawWins", group)}>See wins</Button>
            <Button onClick={() => showRecords(`${label}: losses`, "rawLosses", group)}>See losses</Button>
          </span>
        )}
      </td>
    </tr>
  );

  const winTable = (rows: [string, WinLossReport, GroupRef | null][]) => (
    <div style={{ overflowX: "auto", maxWidth: "100%" }}><table style={{ borderCollapse: "collapse", width: "100%", fontSize: 13 }}>
      <thead>
        <tr style={muted}>
          <th style={cell}>Group</th>
          <th style={cell}>Win rate</th>
          <th style={cell}>Win rate, hero plays left out</th>
          <th style={cell}>Hero plays</th>
          <th style={cell}>Hero share of wins</th>
          <th style={cell}>Execution mistakes</th>
          <th style={cell}>Review state</th>
          <th style={cell}>Records</th>
        </tr>
      </thead>
      <tbody>{rows.map(([l, r, g]) => winRow(l, r, g))}</tbody>
    </table></div>
  );

  const rateRow = (label: string, r: AnalyticsSummary["adr"]) => (
    <tr key={label}>
      <td style={cell}>{label}</td>
      <td style={cell}>{formatRate(r)}</td>
      <td style={cell}>{r.roundsWithValue} of {r.roundsInScope} rounds</td>
      <td style={cell}>{r.reportedMaps} reported maps</td>
      <td style={cell}>{r.mapsWithoutRounds} without round count, {r.mapsInvalid} invalid, {r.discrepancyMaps} disagreeing</td>
    </tr>
  );

  return (
    <section aria-label="Analytics" style={{ display: "flex", flexDirection: "column", gap: 12, maxWidth: 1100 }}>
      <h1 style={{ fontSize: 18, margin: 0 }}>Analytics</h1>
      <p style={muted}>
        Source: recorded primary attempts and map stats. Each rate shows its denominator. Dashes mean nothing was eligible.
        Small samples are not conclusions.
      </p>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Strategy</span>
          <Select value={strategyId} onChange={(e) => setStrategyId(e.target.value)}>
            <option value="">All strategies</option>
            {strategies.map((s) => (
              <option key={s.id} value={s.id}>{s.name}</option>
            ))}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Map name</span>
          <input value={mapName} onChange={(e) => setMapName(e.target.value)} style={field} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Match kind</span>
          <Select value={kind} onChange={(e) => setKind(e.target.value)}>
            <option value="">All kinds</option>
            <option value="official">Official</option>
            <option value="scrim">Scrim</option>
            <option value="ranked">Ranked</option>
            <option value="other">Other</option>
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>From</span>
          <DateField aria-label="From date" value={from} onChange={(e) => setFrom(e.target.value)} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>To</span>
          <DateField aria-label="To date" value={to} onChange={(e) => setTo(e.target.value)} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Last maps</span>
          <Select value={lastMaps} onChange={(e) => setLastMaps(e.target.value)}>
            <option value="">All</option>
            <option value="5">Last 5</option>
            <option value="10">Last 10</option>
            <option value="20">Last 20</option>
          </Select>
        </label>
        <Button variant="primary" onClick={run}>{loading ? "Working…" : "Apply filters"}</Button>
      </div>

      {error && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{error}</p>}
      {!summary && !error && <p style={muted}>Loading figures…</p>}

      {summary && (
        <>
          <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Win and loss</h2>
          <p style={muted}>
            {summary.winLoss.wins} {summary.winLoss.wins === 1 ? "win" : "wins"}, {summary.winLoss.losses} {summary.winLoss.losses === 1 ? "loss" : "losses"} from {summary.winLoss.completed} completed {summary.winLoss.completed === 1 ? "attempt" : "attempts"}.
          </p>
          {winTable([
            ["All versions combined", summary.winLoss, null],
          ])}
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <Button onClick={() => showRecords("Wins", "rawWins")}>Wins</Button>
            <Button onClick={() => showRecords("Losses", "rawLosses")}>Losses</Button>
            <Button onClick={() => showRecords("Flagged", "flagged")}>Hero plays</Button>
            <Button onClick={() => showRecords("Friendly hero wins", "friendlyHeroWins")}>Hero wins</Button>
            <Button onClick={() => showRecords("Execution mistakes", "executionMistakes")}>Execution mistakes</Button>
            <Button onClick={() => showRecords("Unfinished", "unfinished")}>Unfinished</Button>
          </div>

          <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Results by group</h2>
          <label style={{ display: "flex", flexDirection: "column", gap: 4, width: 220 }}>
            <span>Group by</span>
            <Select value={groupBy} onChange={(e) => setGroupBy(e.target.value as GroupBy)}>
              <option value="version">Version</option>
              <option value="map">Map</option>
              <option value="team">Team</option>
              <option value="composition">Composition</option>
            </Select>
          </label>
          {groupBy === "version" && (
            Object.keys(summary.byVersion).length === 0 ? (
              <p style={muted}>No attempts in this scope.</p>
            ) : (
              winTable(Object.entries(summary.byVersion).map(([k, r]): [string, WinLossReport, GroupRef | null] => [k || "Unversioned", r, { dimension: "version", key: k }]))
            )
          )}
          {groupBy === "map" && (
            Object.keys(summary.byMap).length === 0 ? (
              <p style={muted}>No attempts in this scope.</p>
            ) : (
              winTable(Object.entries(summary.byMap).map(([k, r]): [string, WinLossReport, GroupRef | null] => [k || "Unassigned", r, { dimension: "map", key: k }]))
            )
          )}
          {groupBy === "team" && (
            <>
              <p style={muted}>Grouped by the team each match was played for. Unassigned attempts have no match yet.</p>
              {Object.keys(summary.byTeam).length === 0 ? (
                <p style={muted}>No attempts in this scope.</p>
              ) : (
                winTable(Object.entries(summary.byTeam).map(([k, r]): [string, WinLossReport, GroupRef | null] => [groupLabel(k, summary.teamLabels, "Unassigned"), r, { dimension: "team", key: k }]))
              )}
            </>
          )}
          {groupBy === "composition" && (
            <>
              <p style={muted}>Grouped by the composition frozen into each published version. Unversioned attempts are listed as unknown.</p>
              {Object.keys(summary.byComposition).length === 0 ? (
                <p style={muted}>No attempts in this scope.</p>
              ) : (
                winTable(Object.entries(summary.byComposition).map(([k, r]): [string, WinLossReport, GroupRef | null] => [groupLabel(k, summary.compositionLabels, "No composition"), r, { dimension: "composition", key: k }]))
              )}
            </>
          )}

          <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Player rates</h2>
          <p style={muted}>Per-round rates use the player's map stats. Estimated means a source-reported rate stood in for a missing raw total.</p>
          <div style={{ overflowX: "auto", maxWidth: "100%" }}><table style={{ borderCollapse: "collapse", width: "100%", fontSize: 13 }}>
            <thead>
              <tr style={muted}>
                <th style={cell}>Rate</th>
                <th style={cell}>Value</th>
                <th style={cell}>Coverage</th>
                <th style={cell}>Reported</th>
                <th style={cell}>Warnings</th>
              </tr>
            </thead>
            <tbody>
              {rateRow("ADR", summary.adr)}
              {rateRow("ACS", summary.acs)}
              {rateRow("KAST", summary.kast)}
            </tbody>
          </table></div>

          <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>By player</h2>
          <p style={muted}>Each player's own per-round rates. A dash means no eligible rounds.</p>
          {summary.byPlayer.length === 0 ? (
            <p style={muted}>No player stats in this scope.</p>
          ) : (
            <div style={{ overflowX: "auto", maxWidth: "100%" }}><table style={{ borderCollapse: "collapse", width: "100%", fontSize: 13 }}>
              <thead>
                <tr style={muted}>
                  <th style={cell}>Player</th>
                  <th style={cell}>ADR</th>
                  <th style={cell}>ACS</th>
                  <th style={cell}>KAST</th>
                  <th style={cell}>Records</th>
                </tr>
              </thead>
              <tbody>
                {summary.byPlayer.map((p) => (
                  <tr key={p.playerId}>
                    <td style={cell}>{p.displayName}</td>
                    <td style={cell}>{formatRate(p.adr)}</td>
                    <td style={cell}>{formatRate(p.acs)}</td>
                    <td style={cell}>{formatRate(p.kast, 2)}</td>
                    <td style={cell}>
                      <Button onClick={() => showRateRecords(`${p.displayName}: stat rows`, p.playerId)}>Stat rows</Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table></div>
          )}

          <h2 style={{ fontSize: 14, margin: "8px 0 0" }}>Mistake tags</h2>
          {Object.keys(summary.mistakeTagCounts).length === 0 ? (
            <p style={muted}>No mistake tags on completed attempts.</p>
          ) : (
            <div style={{ overflowX: "auto", maxWidth: "100%" }}><table style={{ borderCollapse: "collapse", fontSize: 13 }}>
              <tbody>
                {Object.entries(summary.mistakeTagCounts).map(([tag, n]) => (
                  <tr key={tag}><td style={cell}>{tag}</td><td style={cell}>{n} rounds</td></tr>
                ))}
              </tbody>
            </table></div>
          )}
        </>
      )}

      {drill && (
        <div aria-label="Records behind this figure" style={{ border: "1px solid #303641", borderRadius: 8, padding: 12 }}>
          <strong style={{ fontSize: 13 }}>{drill.label}: {drill.ids.length} records</strong>
          <p style={muted}>Attempt IDs for attempt figures. Map and player IDs (map:player) for player rates.</p>
          <ul style={{ margin: "6px 0 0", paddingLeft: 18, fontFamily: "monospace", fontSize: 12 }}>
            {drill.ids.map((id) => <li key={id}>{id}</li>)}
          </ul>
          <Button onClick={() => setDrill(null)}>Close</Button>
        </div>
      )}
    </section>
  );
}
