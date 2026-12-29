import { useEffect, useState } from "react";
import { Button } from "../../ui/Button";
import type { Marker } from "../../services/filmApi";
import {
  CATEGORY_LABELS,
  DEFAULT_TAGS,
  observationApi,
  type ObservationCategory,
  type Rating,
} from "../../services/observationApi";
import type { Player } from "../../services/rosterApi";
import { Select } from "../../ui/controls";

const field = { font: "inherit", padding: 6, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 } as const;
const muted = { color: "#a0a7b4", fontSize: 12 } as const;

const RATINGS: Rating[] = ["good", "mixed", "poor", "unknown"];
const HERO = ["unknown", "yes", "no"] as const;

/**
 * Observation for one clip. Design and execution are rated separately, and the round result is never
 * used to fill either rating. The clip is linked by its marker. Attempt links show the attempts
 * that already point at this clip.
 */
export function ObservationForm({ marker, players, onSaved }: { marker: Marker; players: Player[]; onSaved: () => void }) {
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState<ObservationCategory>("execution");
  const [tags, setTags] = useState<string[]>([]);
  const [customTags, setCustomTags] = useState("");
  const [playerIds, setPlayerIds] = useState<string[]>([]);
  const [heroOurs, setHeroOurs] = useState<(typeof HERO)[number]>("unknown");
  const [heroTheirs, setHeroTheirs] = useState<(typeof HERO)[number]>("unknown");
  const [design, setDesign] = useState<Rating>("unknown");
  const [execution, setExecution] = useState<Rating>("unknown");
  const [detail, setDetail] = useState("");
  const [linked, setLinked] = useState<string[]>([]);
  const [message, setMessage] = useState<string | null>(null);

  useEffect(() => {
    observationApi.attemptsForClip(marker.id).then(setLinked).catch(() => setLinked([]));
  }, [marker.id]);

  const toggle = <T extends string>(list: T[], value: T, set: (v: T[]) => void) =>
    set(list.includes(value) ? list.filter((x) => x !== value) : [...list, value]);

  const save = async () => {
    if (!title.trim()) {
      setMessage("Give the observation a title.");
      return;
    }
    try {
      const extra = customTags.split(",").map((t) => t.trim()).filter(Boolean);
      await observationApi.create({
        title: title.trim(),
        category,
        detail,
        executionStage: null,
        followUp: "",
        playerIds,
        tags: [...tags, ...extra],
        heroOurs: heroOurs === "unknown" ? null : heroOurs,
        heroTheirs: heroTheirs === "unknown" ? null : heroTheirs,
        attemptIds: [],
        markerIds: [marker.id],
        quality: [
          { axis: "design", rating: design, rationale: "" },
          { axis: "execution", rating: execution, rationale: "" },
        ],
      });
      setTitle("");
      setDetail("");
      setCustomTags("");
      setTags([]);
      setPlayerIds([]);
      setMessage("Observation saved for this clip.");
      onSaved();
    } catch (e) {
      setMessage(e && typeof e === "object" && "message" in e ? String((e as { message: unknown }).message) : "Could not save.");
    }
  };

  return (
    <fieldset style={{ border: "1px solid #303641", borderRadius: 8, padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
      <legend style={{ fontSize: 14, padding: "0 4px" }}>Observation for {marker.note || "this clip"}</legend>
      <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <span>What happened</span>
        <input value={title} onChange={(e) => setTitle(e.target.value)} style={field} />
      </label>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Category</span>
          <Select value={category} onChange={(e) => setCategory(e.target.value as ObservationCategory)} style={field}>
            {(Object.keys(CATEGORY_LABELS) as ObservationCategory[]).map((c) => (
              <option key={c} value={c}>{CATEGORY_LABELS[c]}</option>
            ))}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Our hero play</span>
          <Select value={heroOurs} onChange={(e) => setHeroOurs(e.target.value as typeof heroOurs)} style={field}>
            {HERO.map((h) => <option key={h} value={h}>{h}</option>)}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Their hero play</span>
          <Select value={heroTheirs} onChange={(e) => setHeroTheirs(e.target.value as typeof heroTheirs)} style={field}>
            {HERO.map((h) => <option key={h} value={h}>{h}</option>)}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Design quality</span>
          <Select value={design} onChange={(e) => setDesign(e.target.value as Rating)} style={field}>
            {RATINGS.map((r) => <option key={r} value={r}>{r}</option>)}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
          <span>Execution quality</span>
          <Select value={execution} onChange={(e) => setExecution(e.target.value as Rating)} style={field}>
            {RATINGS.map((r) => <option key={r} value={r}>{r}</option>)}
          </Select>
        </label>
      </div>
      <div>
        <span style={muted}>Tags</span>
        <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginTop: 4 }}>
          {DEFAULT_TAGS.map((t) => (
            <button
              key={t}
              type="button"
              aria-pressed={tags.includes(t)}
              onClick={() => toggle(tags, t, setTags)}
              style={{ ...field, cursor: "pointer", background: tags.includes(t) ? "#303641" : "#20242c" }}
            >
              {t}
            </button>
          ))}
        </div>
        <label style={{ display: "flex", flexDirection: "column", gap: 4, marginTop: 6 }}>
          <span style={muted}>Custom tags (comma separated)</span>
          <input value={customTags} onChange={(e) => setCustomTags(e.target.value)} style={field} />
        </label>
      </div>
      <div>
        <span style={muted}>Players</span>
        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 4 }}>
          {players.map((p) => (
            <label key={p.id} style={{ display: "flex", gap: 4, alignItems: "center" }}>
              <input type="checkbox" checked={playerIds.includes(p.id)} onChange={() => toggle(playerIds, p.id, setPlayerIds)} />
              {p.displayName}
            </label>
          ))}
          {players.length === 0 && <span style={muted}>Add players in Roster to tag them.</span>}
        </div>
      </div>
      <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
        <span>Detail</span>
        <input value={detail} onChange={(e) => setDetail(e.target.value)} style={field} />
      </label>
      <p style={muted}>
        Attempts linked to this clip: {linked.length === 0 ? "none yet" : linked.join(", ")}
      </p>
      <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
        <Button variant="primary" onClick={save}>Save observation</Button>
        {message && <span role="status" style={muted}>{message}</span>}
      </div>
    </fieldset>
  );
}
