// Attempts recorded on this map, by round. Each attempt links to its strategy and to its clips.
// Read-only: attempts are edited from the strategy page.
import { useEffect, useState } from "react";
import { attemptApi, type AttemptRow } from "../../services/attemptApi";
import { strategyApi } from "../../services/strategyApi";
import { observationApi } from "../../services/observationApi";
import type { Marker } from "../../services/filmApi";
import { RecordLink } from "../../ui/blocks";
import { formatClock } from "../film/clock";
import type { ClipTarget } from "../../shell/clipJump";

interface MapAttempt {
  attempt: AttemptRow;
  strategyId: string;
  strategyName: string;
  clips: Marker[];
}

export function MapAttempts({
  mapId,
  onOpenStrategy,
  onOpenClip,
}: {
  mapId: string;
  onOpenStrategy?: ((strategyId: string) => void) | undefined;
  onOpenClip?: ((target: ClipTarget) => void) | undefined;
}) {
  const [items, setItems] = useState<MapAttempt[] | null>(null);

  useEffect(() => {
    let cancelled = false;
    setItems(null);
    void (async () => {
      try {
        const strategies = await strategyApi.list();
        const found: MapAttempt[] = [];
        for (const s of strategies) {
          const rows = await attemptApi.list(s.id, "all", null);
          for (const attempt of rows.filter((a) => a.mapId === mapId && a.roundNo !== null)) {
            const clips = await observationApi.clipsForAttempt(attempt.id).catch(() => []);
            found.push({ attempt, strategyId: s.id, strategyName: s.name, clips });
          }
        }
        found.sort((a, b) => (a.attempt.roundNo ?? 0) - (b.attempt.roundNo ?? 0) || a.attempt.callOrder - b.attempt.callOrder);
        if (!cancelled) setItems(found);
      } catch {
        if (!cancelled) setItems([]);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [mapId]);

  if (items === null) return <p style={{ color: "var(--text-secondary)", margin: 0 }}>Loading attempts…</p>;
  return (
    <section aria-label="Attempts on this map" style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 13 }}>
      <h2 style={{ fontSize: 14, margin: 0 }}>Attempts on this map</h2>
      {items.length === 0 && <p style={{ color: "var(--text-secondary)", margin: 0 }}>No attempts linked to a round on this map yet.</p>}
      <ul style={{ margin: 0, paddingLeft: 18, display: "flex", flexDirection: "column", gap: 6 }}>
        {items.map((item) => (
          <li key={item.attempt.id}>
            <span>Round {item.attempt.roundNo} · </span>
            <RecordLink label={item.strategyName} onOpen={onOpenStrategy ? () => onOpenStrategy(item.strategyId) : undefined} />
            <span style={{ color: "var(--text-secondary)" }}> · {item.attempt.kind}{item.attempt.stageReached ? ` · ${item.attempt.stageReached}` : ""}</span>
            {item.clips.map((c) => (
              <span key={c.id}>
                {" "}
                <RecordLink
                  label={`clip ${formatClock(c.atMs)}`}
                  onOpen={onOpenClip ? () => onOpenClip({ videoId: c.videoId, atMs: c.atMs }) : undefined}
                />
              </span>
            ))}
          </li>
        ))}
      </ul>
    </section>
  );
}
