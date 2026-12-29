import { useEffect, useState } from "react";
import { strategyApi, isWireError, type AssetInfo } from "../../services/strategyApi";
import type { BoardBackground } from "./board";
import { Button } from "../../ui/Button";
import { Select } from "../../ui/controls";

/**
 * Chooses the map picture for the board from the pictures attached to this strategy, and loads it
 * for drawing. Nothing is uploaded; the board stores only the picture's hash and size.
 */
export function MapPictureControls({
  strategyId,
  background,
  writable,
  onChange,
  onImageUrl,
  onPlace,
}: {
  strategyId: string;
  background: BoardBackground | null;
  writable: boolean;
  onChange: (bg: BoardBackground | null) => void;
  onImageUrl: (url: string | null) => void;
  /** Starts placing the chosen picture on the board, by clicking where it should go. */
  onPlace: (img: AssetInfo) => void;
}) {
  const [images, setImages] = useState<AssetInfo[]>([]);
  const [choice, setChoice] = useState("");
  const [error, setError] = useState<string | null>(null);
  const sha = background?.assetSha256 ?? null;

  useEffect(() => {
    strategyApi.images(strategyId).then(setImages).catch(() => setImages([]));
  }, [strategyId, sha]);

  useEffect(() => {
    let cancelled = false;
    if (!sha) {
      onImageUrl(null);
      return;
    }
    strategyApi
      .imageData(strategyId, sha)
      .then((url) => {
        if (!cancelled) onImageUrl(url);
      })
      .catch((e: unknown) => {
        if (cancelled) return;
        onImageUrl(null);
        setError(isWireError(e) ? e.message : "The map picture could not be loaded.");
      });
    return () => {
      cancelled = true;
    };
    // The URL depends on the picture, not on the object it sits in.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId, sha]);

  const use = () => {
    const picked = images.find((img) => img.sha256 === choice);
    if (!picked) return;
    setError(null);
    onChange({ assetSha256: picked.sha256, widthPx: picked.width, heightPx: picked.height });
  };

  return (
    <div aria-label="Map picture" style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap", marginBottom: 8 }}>
      <span style={{ color: "#a0a7b4", fontSize: 13 }}>
        {background ? `Map picture ${background.widthPx}×${background.heightPx}` : "Placeholder map"}
      </span>
      {writable && images.length > 0 && (
        <>
          <Select aria-label="Attached picture" value={choice} onChange={(e) => setChoice(e.target.value)}>
            <option value="">Choose a picture</option>
            {images.map((img) => (
              <option key={img.id} value={img.sha256}>
                {img.displayName} ({img.width}×{img.height})
              </option>
            ))}
          </Select>
          <Button disabled={!choice} onClick={use}>Use as map picture</Button>
          <Button
            disabled={!choice}
            onClick={() => {
              const picked = images.find((img) => img.sha256 === choice);
              if (picked) onPlace(picked);
            }}
          >
            Place on board
          </Button>
        </>
      )}
      {writable && background && <Button onClick={() => onChange(null)}>Remove map picture</Button>}
      {images.length === 0 && <span style={{ color: "#a0a7b4", fontSize: 13 }}>Attach a PNG under Images in the strategy to use it here.</span>}
      {error && <span role="alert" style={{ color: "#ff8a80", fontSize: 13 }}>{error}</span>}
    </div>
  );
}
