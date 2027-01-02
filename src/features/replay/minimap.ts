// Map art for the replay playback. Images and conversion values come from the valorant-api.com
// maps endpoint and are bundled under public/maps. Maps not listed here keep the walked-path
// background. Riot Games owns the art; the app shows it as the map picture only.
//
// Conversion, checked on the Ascent sample (all 13,571 position samples land on the map floor, and
// the callouts sit on their areas): the X game coordinate drives the image V axis and the Y game
// coordinate drives the image U axis, with the multipliers and offsets from the API.

export interface MapArt {
  /** Path of the bundled minimap picture, served from the public folder. */
  imageUrl: string;
  xMultiplier: number;
  xScalarToAdd: number;
  yMultiplier: number;
  yScalarToAdd: number;
}

const MAP_ART: Record<string, Omit<MapArt, "imageUrl"> & { file: string }> = {
  "Ascent": { file: "ascent.png", xMultiplier: 7e-05, xScalarToAdd: 0.813895, yMultiplier: -7e-05, yScalarToAdd: 0.573242 },
  "Split": { file: "split.png", xMultiplier: 7.8e-05, xScalarToAdd: 0.842188, yMultiplier: -7.8e-05, yScalarToAdd: 0.697578 },
  "Fracture": { file: "fracture.png", xMultiplier: 7.8e-05, xScalarToAdd: 0.556952, yMultiplier: -7.8e-05, yScalarToAdd: 1.155886 },
  "Bind": { file: "bind.png", xMultiplier: 5.9e-05, xScalarToAdd: 0.576941, yMultiplier: -5.9e-05, yScalarToAdd: 0.967566 },
  "Breeze": { file: "breeze.png", xMultiplier: 7e-05, xScalarToAdd: 0.465123, yMultiplier: -7e-05, yScalarToAdd: 0.833078 },
  "Abyss": { file: "abyss.png", xMultiplier: 8.1e-05, xScalarToAdd: 0.5, yMultiplier: -8.1e-05, yScalarToAdd: 0.5 },
  "Lotus": { file: "lotus.png", xMultiplier: 7.2e-05, xScalarToAdd: 0.454789, yMultiplier: -7.2e-05, yScalarToAdd: 0.917752 },
  "Sunset": { file: "sunset.png", xMultiplier: 7.8e-05, xScalarToAdd: 0.5, yMultiplier: -7.8e-05, yScalarToAdd: 0.515625 },
  "Pearl": { file: "pearl.png", xMultiplier: 7.8e-05, xScalarToAdd: 0.480469, yMultiplier: -7.8e-05, yScalarToAdd: 0.916016 },
  "Summit": { file: "summit.png", xMultiplier: 7.5e-05, xScalarToAdd: 0.047401, yMultiplier: -7.5e-05, yScalarToAdd: 0.978891 },
  "Icebox": { file: "icebox.png", xMultiplier: 7.2e-05, xScalarToAdd: 0.460214, yMultiplier: -7.2e-05, yScalarToAdd: 0.304687 },
  "Corrode": { file: "corrode.png", xMultiplier: 7e-05, xScalarToAdd: 0.526158, yMultiplier: -7e-05, yScalarToAdd: 0.5 },
  "Haven": { file: "haven.png", xMultiplier: 7.5e-05, xScalarToAdd: 1.09345, yMultiplier: -7.5e-05, yScalarToAdd: 0.642728 },
};

export function mapArtFor(mapName: string | null): MapArt | null {
  if (!mapName) return null;
  const row = MAP_ART[mapName];
  if (!row) return null;
  return { imageUrl: `/maps/${row.file}`, xMultiplier: row.xMultiplier, xScalarToAdd: row.xScalarToAdd, yMultiplier: row.yMultiplier, yScalarToAdd: row.yScalarToAdd };
}

/** Game position to normalized image coordinates (0..1 on each axis). */
export function toImageFraction(art: MapArt, x: number, y: number): { u: number; v: number } {
  return {
    u: y * art.xMultiplier + art.xScalarToAdd,
    v: x * art.yMultiplier + art.yScalarToAdd,
  };
}
