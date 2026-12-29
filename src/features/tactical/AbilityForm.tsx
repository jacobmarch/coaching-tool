// Fields for an ability placed on the board. Agent and patch names come from the local catalog,
// but they are typed into the board as text, so a later catalog change never rewrites the board.

import { useEffect, useState } from "react";
import { compApi } from "../../services/compApi";
import { ABILITY_NOTE_MAX, ABILITY_SLOTS, checkAbilityInfo, type AbilityInfo, type AbilitySlot } from "./abilities";
import { Select } from "../../ui/controls";

const fieldStyle = { font: "inherit", padding: 4, background: "#20242c", color: "#e8eaed", border: "1px solid #303641", borderRadius: 6 } as const;

export interface CatalogNames {
  agents: string[];
  patches: string[];
}

/** Loads agent and patch names once. A missing catalog leaves both lists empty, and typing still works. */
export function useCatalogNames(): CatalogNames {
  const [names, setNames] = useState<CatalogNames>({ agents: [], patches: [] });
  useEffect(() => {
    let live = true;
    compApi
      .catalog()
      .then((c) => {
        if (live) setNames({ agents: c.agents.map((a) => a[1]), patches: c.patches.map((p) => p[1]) });
      })
      .catch(() => {
        if (live) setNames({ agents: [], patches: [] });
      });
    return () => {
      live = false;
    };
  }, []);
  return names;
}

/** An ability's fields. Controlled: the parent keeps the values. */
export function AbilityFields({ value, onChange, catalog }: { value: AbilityInfo; onChange: (next: AbilityInfo) => void; catalog: CatalogNames }) {
  const set = <K extends keyof AbilityInfo>(key: K, v: AbilityInfo[K]) => onChange({ ...value, [key]: v });
  const problem = checkAbilityInfo(value);
  const listId = "ability-agents";
  const patchListId = "ability-patches";
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 6, fontSize: 12 }}>
      <label style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        Agent
        <input list={listId} value={value.agentName} onChange={(e) => set("agentName", e.target.value)} style={fieldStyle} />
        <datalist id={listId}>{catalog.agents.map((a) => <option key={a} value={a} />)}</datalist>
      </label>
      <label style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        Patch
        <input list={patchListId} value={value.patchLabel} onChange={(e) => set("patchLabel", e.target.value)} style={fieldStyle} />
        <datalist id={patchListId}>{catalog.patches.map((p) => <option key={p} value={p} />)}</datalist>
      </label>
      <div style={{ display: "flex", gap: 6 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, flex: 1 }}>
          Slot
          <Select value={value.slot} onChange={(e) => set("slot", e.target.value as AbilitySlot)} style={fieldStyle}>
            {ABILITY_SLOTS.map((s) => <option key={s} value={s}>{s}</option>)}
          </Select>
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, flex: 3 }}>
          Ability
          <input value={value.abilityName} onChange={(e) => set("abilityName", e.target.value)} style={fieldStyle} />
        </label>
      </div>
      <div style={{ display: "flex", gap: 6 }}>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, flex: 1 }}>
          Delay (ms)
          <input type="number" min={0} max={600000} step={100} value={value.delayMs} onChange={(e) => set("delayMs", Math.round(Number(e.target.value)))} style={fieldStyle} />
        </label>
        <label style={{ display: "flex", flexDirection: "column", gap: 2, flex: 1 }}>
          Duration (ms, blank if unknown)
          <input
            type="number"
            min={0}
            max={600000}
            step={100}
            value={value.durationMs ?? ""}
            onChange={(e) => set("durationMs", e.target.value === "" ? null : Math.round(Number(e.target.value)))}
            style={fieldStyle}
          />
        </label>
      </div>
      <label style={{ display: "flex", gap: 6, alignItems: "center" }}>
        <input type="checkbox" checked={value.estimate} onChange={(e) => set("estimate", e.target.checked)} />
        Estimate (values are approximate, drawn dashed)
      </label>
      <div style={{ color: "#ffb74d" }}>
        {value.verified ? "Verified from a recorded source." : "Unverified. No source is recorded for these values."}
      </div>
      <label style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        Lineup note ({value.note.length}/{ABILITY_NOTE_MAX})
        <textarea rows={2} value={value.note} onChange={(e) => set("note", e.target.value)} style={fieldStyle} />
      </label>
      {problem && <p role="alert" style={{ color: "#ff8a80", margin: 0 }}>{problem}</p>}
    </div>
  );
}

/** Edits a placed ability. Values stay local until Save, so typing is one undo step, not one per key. */
export function AbilityEditor({ info, catalog, onSave }: { info: AbilityInfo; catalog: CatalogNames; onSave: (next: AbilityInfo) => void }) {
  const [draft, setDraft] = useState(info);
  const dirty = JSON.stringify(draft) !== JSON.stringify(info);
  const problem = checkAbilityInfo(draft);
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
      <AbilityFields value={draft} onChange={setDraft} catalog={catalog} />
      <button type="button" disabled={!dirty || problem !== null} onClick={() => onSave(draft)}>
        Save ability
      </button>
    </div>
  );
}
