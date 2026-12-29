import { useEffect, useState } from "react";
import { compApi } from "../../services/compApi";
import { isWireError, strategyApi } from "../../services/strategyApi";
import { Select } from "../../ui/controls";

/** Links the plan to one composition for its map. Clearing the link is allowed. */
export function CompositionLink({
  strategyId,
  map,
  revision,
  compositionId,
  onChanged,
}: {
  strategyId: string;
  map: string;
  revision: number;
  compositionId: string | null;
  onChanged: (revision: number) => void;
}) {
  const [options, setOptions] = useState<[string, string, string][]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!map.trim()) return;
    compApi
      .list(map)
      .then(setOptions)
      .catch(() => setError("Compositions for this map could not be listed."));
  }, [map]);

  const change = async (value: string) => {
    setError(null);
    try {
      const next = await strategyApi.setComposition(strategyId, revision, value || null);
      onChanged(next);
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "The composition could not be linked.");
    }
  };

  return (
    <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", marginTop: 12 }}>
      <label style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>Composition
        <Select aria-label="Linked composition" value={compositionId ?? ""} onChange={(e) => void change(e.target.value)} disabled={!map.trim()}>
          <option value="">None</option>
          {options.map(([id, name, kind]) => <option key={id} value={id}>{name} ({kind})</option>)}
        </Select>
      </label>
      {!map.trim() && <span style={{ color: "#a0a7b4", fontSize: 12 }}>Set the map to choose a composition.</span>}
      {options.length === 0 && map.trim() && <span style={{ color: "#a0a7b4", fontSize: 12 }}>No compositions for this map yet.</span>}
      {error && <span role="alert" style={{ color: "#ff8a80" }}>{error}</span>}
    </div>
  );
}
