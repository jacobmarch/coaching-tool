// Map art helpers for the replay playback. No art ships here yet: the files come from the
// valorant-api.com maps endpoint once the host is allowed. Until then every map has no art and
// the playback falls back to the walked-path background.
//
// Conversion is unverified until it is checked against the Ascent sample: the valorant-api
// multipliers are expected to give a normalized image coordinate (0..1) from a game position.

export interface MapArt {
  /** Image URL or bundled asset path for the minimap picture. */
  imageUrl: string;
  xMultiplier: number;
  xScalarToAdd: number;
  yMultiplier: number;
  yScalarToAdd: number;
}

/** Map name to art. Empty until the art files are added in their own pull request. */
const MAP_ART: Record<string, MapArt> = {};

export function mapArtFor(mapName: string | null): MapArt | null {
  if (!mapName) return null;
  return MAP_ART[mapName] ?? null;
}

/** Game position to normalized image coordinates (0..1 on each axis). */
export function toImageFraction(art: MapArt, x: number, y: number): { u: number; v: number } {
  return {
    u: x * art.xMultiplier + art.xScalarToAdd,
    v: y * art.yMultiplier + art.yScalarToAdd,
  };
}
