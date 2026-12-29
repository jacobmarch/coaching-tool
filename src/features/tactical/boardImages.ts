// Loads the map and lineup pictures a board shows, as data URLs, for the sheet, the exports and
// presentation mode. Bytes come from Rust only for pictures attached to this strategy.

import { useEffect, useState } from "react";
import { strategyApi } from "../../services/strategyApi";
import type { BoardDoc } from "./board";
import type { SheetImages } from "./sheet";

/** Distinct picture hashes the board refers to, map picture first. */
export function pictureHashes(doc: BoardDoc): string[] {
  const hashes = new Set<string>();
  if (doc.background) hashes.add(doc.background.assetSha256);
  for (const pic of doc.pictures) hashes.add(pic.assetSha256);
  return [...hashes];
}

/** Reads every picture the board refers to. Rejects if any picture cannot be read: a sheet must not drop one silently. */
export async function loadSheetImages(strategyId: string, doc: BoardDoc): Promise<SheetImages> {
  const entries = await Promise.all(
    pictureHashes(doc).map(async (sha) => [sha, await strategyApi.imageData(strategyId, sha)] as const),
  );
  const pictures = Object.fromEntries(entries);
  const background = doc.background ? pictures[doc.background.assetSha256] : undefined;
  return background === undefined ? { pictures } : { background, pictures };
}

/** Loads the pictures for a board. `ready` is false until every picture has arrived. */
export function useSheetImages(strategyId: string, doc: BoardDoc): { images: SheetImages; ready: boolean; error: string | null } {
  const hashes = pictureHashes(doc).join(",");
  const [state, setState] = useState<{ key: string; images: SheetImages; error: string | null }>({
    key: "",
    images: { pictures: {} },
    error: null,
  });
  useEffect(() => {
    let cancelled = false;
    loadSheetImages(strategyId, doc)
      .then((images) => {
        if (!cancelled) setState({ key: `${strategyId}|${hashes}`, images, error: null });
      })
      .catch(() => {
        if (!cancelled) setState({ key: `${strategyId}|${hashes}`, images: { pictures: {} }, error: "A picture could not be read, so the sheet waits." });
      });
    return () => {
      cancelled = true;
    };
    // The document's picture set is the only input that matters here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [strategyId, hashes]);
  const ready = state.key === `${strategyId}|${hashes}`;
  return { images: state.images, ready, error: ready ? state.error : null };
}
