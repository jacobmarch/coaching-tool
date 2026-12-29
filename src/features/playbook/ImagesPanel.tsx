import { useCallback, useEffect, useState } from "react";
import { strategyApi, isWireError, type AssetInfo } from "../../services/strategyApi";
import { Button } from "../../ui/Button";

/** PNG pictures attached to a strategy. The file is chosen in a native dialog; nothing is uploaded. */
export function ImagesPanel({ strategyId }: { strategyId: string }) {
  const [images, setImages] = useState<AssetInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setImages(await strategyApi.images(strategyId));
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "Could not load the images.");
    }
  }, [strategyId]);

  useEffect(() => {
    void load();
  }, [load]);

  const attach = async () => {
    setBusy(true);
    setError(null);
    try {
      const added = await strategyApi.attachImage(strategyId);
      if (added) await load();
    } catch (e: unknown) {
      setError(isWireError(e) ? e.message : "The image could not be attached.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <section aria-label="Images" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
      <h2 style={{ fontSize: 15, margin: 0 }}>Images</h2>
      <p style={{ margin: 0, color: "#a0a7b4", fontSize: 13 }}>
        PNG screenshots up to 8 MB. They are stored on this computer and included in backups.
      </p>
      <div>
        <Button disabled={busy} onClick={() => void attach()}>Attach PNG…</Button>
      </div>
      {error && <p role="alert" style={{ margin: 0, color: "#f08a8a" }}>{error}</p>}
      {images.length === 0 ? (
        <p style={{ margin: 0, color: "#a0a7b4" }}>No images attached.</p>
      ) : (
        <ul style={{ margin: 0, paddingLeft: 18 }}>
          {images.map((img) => (
            <li key={img.id}>
              {img.displayName} · {img.width}×{img.height} · {Math.max(1, Math.round(img.bytes / 1024))} KB
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
