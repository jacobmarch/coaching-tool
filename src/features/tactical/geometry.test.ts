import { describe, expect, it } from "vitest";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  displayRect,
  distanceMetres,
  fittedRect,
  imageToScreen,
  screenToImage,
  zoomAt,
  type View,
} from "./geometry";

const near = (a: number, b: number, eps = 1e-6) => expect(Math.abs(a - b)).toBeLessThan(eps);

function view(over: Partial<View> = {}): View {
  return { container: { width: 1000, height: 600 }, imageAspect: 1, zoom: 1, panX: 0, panY: 0, ...over };
}

describe("letterboxing", () => {
  it("centers a wide image vertically in a tall container", () => {
    const r = fittedRect({ width: 500, height: 800 }, 2);
    expect(r).toEqual({ x: 0, y: (800 - 250) / 2, width: 500, height: 250 });
  });

  it("centers a tall image horizontally in a wide container", () => {
    const r = fittedRect({ width: 1000, height: 400 }, 0.5);
    expect(r.height).toBe(400);
    near(r.width, 200);
    near(r.x, 400);
  });
});

describe("round trips", () => {
  const aspects = [0.5, 1, 16 / 9];
  const zooms = [0.25, 1, 3.7, 8];
  const points = [
    { x: 0, y: 0 },
    { x: 0.5, y: 0.5 },
    { x: 1, y: 1 },
    { x: 0.123456, y: 0.87654 },
  ];
  for (const imageAspect of aspects) {
    for (const zoom of zooms) {
      it(`maps image -> screen -> image at aspect ${imageAspect.toFixed(2)} zoom ${zoom}`, () => {
        const v = view({ imageAspect, zoom, panX: 17, panY: -9 });
        for (const p of points) {
          const back = screenToImage(imageToScreen(p, v), v);
          near(back.x, p.x);
          near(back.y, p.y);
        }
      });
    }
  }

  it("keeps the image corners on the displayed rectangle", () => {
    const v = view({ imageAspect: 16 / 9, zoom: 2 });
    const r = displayRect(v);
    const tl = imageToScreen({ x: 0, y: 0 }, v);
    const br = imageToScreen({ x: 1, y: 1 }, v);
    near(tl.x, r.x);
    near(tl.y, r.y);
    near(br.x, r.x + r.width);
    near(br.y, r.y + r.height);
  });
});

describe("zoomAt", () => {
  it("keeps the point under the cursor fixed", () => {
    const v = view({ imageAspect: 16 / 9 });
    const cursor = { x: 300, y: 250 };
    const before = screenToImage(cursor, v);
    const after = zoomAt(v, cursor, 2.5);
    const again = screenToImage(cursor, after);
    near(again.x, before.x);
    near(again.y, before.y);
  });

  it("clamps zoom to the supported range", () => {
    expect(zoomAt(view(), { x: 0, y: 0 }, 1000).zoom).toBe(MAX_ZOOM);
    expect(zoomAt(view(), { x: 0, y: 0 }, 0.0001).zoom).toBe(MIN_ZOOM);
  });
});

describe("calibrated distance", () => {
  const cal = { widthMetres: 200, heightMetres: 100 };

  it("is zero for the same point", () => {
    expect(distanceMetres({ x: 0.2, y: 0.2 }, { x: 0.2, y: 0.2 }, cal)).toBe(0);
  });

  it("corrects for aspect: a full-width move is the map width", () => {
    expect(distanceMetres({ x: 0, y: 0.5 }, { x: 1, y: 0.5 }, cal)).toBeCloseTo(200);
  });

  it("uses the height scale on the vertical axis", () => {
    expect(distanceMetres({ x: 0.5, y: 0 }, { x: 0.5, y: 1 }, cal)).toBeCloseTo(100);
  });

  it("combines axes with the Pythagorean distance", () => {
    expect(distanceMetres({ x: 0, y: 0 }, { x: 1, y: 1 }, cal)).toBeCloseTo(Math.hypot(200, 100));
  });
});
