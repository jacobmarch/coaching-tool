// "Used in" for a strategy: the clips that mark it and the practice activities that run it.
// Every item is a link. Data comes from the existing film and practice records.
import { useEffect, useState } from "react";
import { filmApi, type Marker } from "../../services/filmApi";
import { practiceApi, type PlanSummary } from "../../services/practiceApi";
import { RecordLink } from "../../ui/blocks";
import { formatClock } from "../film/clock";
import type { ClipTarget } from "../../shell/clipJump";

interface PracticeUse {
  planId: string;
  planTitle: string;
  activityTitle: string;
}

export function StrategyUsage({
  strategyId,
  onOpenClip,
  onOpenPractice,
}: {
  strategyId: string;
  onOpenClip: (target: ClipTarget) => void;
  onOpenPractice: (planId: string) => void;
}) {
  const [clips, setClips] = useState<Marker[] | null>(null);
  const [practices, setPractices] = useState<PracticeUse[] | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const markers = await filmApi.allMarkers();
        if (!cancelled) setClips(markers.filter((m) => m.strategyId === strategyId));
      } catch {
        if (!cancelled) setClips([]);
      }
      try {
        const plans: PlanSummary[] = await practiceApi.list();
        const uses: PracticeUse[] = [];
        for (const plan of plans.filter((p) => !p.isTemplate)) {
          const detail = await practiceApi.get(plan.id);
          for (const a of detail.activities) {
            if (a.strategyId === strategyId) uses.push({ planId: plan.id, planTitle: plan.title, activityTitle: a.title });
          }
        }
        if (!cancelled) setPractices(uses);
      } catch {
        if (!cancelled) setPractices([]);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [strategyId]);

  return (
    <section aria-label="Used in" style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 13 }}>
      <h2 style={{ fontSize: 14, margin: 0 }}>Used in</h2>
      {clips === null || practices === null ? (
        <p style={{ color: "var(--text-secondary)", margin: 0 }}>Loading…</p>
      ) : (
        <>
          <div>
            <strong>Clips</strong>
            {clips.length === 0 && <span style={{ color: "var(--text-secondary)" }}> · none yet</span>}
            <ul style={{ margin: "4px 0 0", paddingLeft: 18 }}>
              {clips.map((m) => (
                <li key={m.id}>
                  <RecordLink
                    label={`${formatClock(m.atMs)} ${m.note || "clip"}`}
                    onOpen={() => onOpenClip({ videoId: m.videoId, atMs: m.atMs })}
                  />
                </li>
              ))}
            </ul>
          </div>
          <div>
            <strong>Practice</strong>
            {practices.length === 0 && <span style={{ color: "var(--text-secondary)" }}> · none yet</span>}
            <ul style={{ margin: "4px 0 0", paddingLeft: 18 }}>
              {practices.map((u, i) => (
                <li key={`${u.planId}-${i}`}>
                  <RecordLink label={`${u.activityTitle} (${u.planTitle})`} onOpen={() => onOpenPractice(u.planId)} />
                </li>
              ))}
            </ul>
          </div>
        </>
      )}
    </section>
  );
}
