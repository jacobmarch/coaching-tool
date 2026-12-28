// Renderer-independent geometry for the tactical board. Positions are stored as normalized image
// coordinates in [0, 1], origin top-left, x right, y down. Screen mapping letterboxes the image
// so its aspect ratio is kept. Distances use the calibrated map size, never raw normalized units.

export interface Point {
  x: number;
  y: number;
}

export interface Size {
  width: number;
  height: number;
}

export interface View {
  /** Size of the drawing area in CSS pixels. */
  container: Size;
  /** Image width / height, from the map image itself. */
  imageAspect: number;
  zoom: number;
  /** Screen-pixel offset of the fitted image's top-left corner. */
  panX: number;
  panY: number;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 8;

/** Rectangle the image occupies at zoom 1 and zero pan, centered in the container (letterboxed). */
export function fittedRect(container: Size, imageAspect: number): Rect {
  const containerAspect = container.width / container.height;
  if (containerAspect > imageAspect) {
    const height = container.height;
    const width = height * imageAspect;
    return { x: (container.width - width) / 2, y: 0, width, height };
  }
  const width = container.width;
  const height = width / imageAspect;
  return { x: 0, y: (container.height - height) / 2, width, height };
}

/** Rectangle the image occupies after zoom and pan. */
export function displayRect(view: View): Rect {
  const base = fittedRect(view.container, view.imageAspect);
  const width = base.width * view.zoom;
  const height = base.height * view.zoom;
  return { x: base.x + view.panX, y: base.y + view.panY, width, height };
}

export function imageToScreen(p: Point, view: View): Point {
  const r = displayRect(view);
  return { x: r.x + p.x * r.width, y: r.y + p.y * r.height };
}

/** Inverse mapping. Points outside the image come back outside [0, 1]; callers decide what to do. */
export function screenToImage(p: Point, view: View): Point {
  const r = displayRect(view);
  return { x: (p.x - r.x) / r.width, y: (p.y - r.y) / r.height };
}

/**
 * Zoom so the image point under the cursor stays under the cursor. Zoom is clamped; pan is
 * recomputed from the anchor, so repeated zooms do not drift.
 */
export function zoomAt(view: View, screenAnchor: Point, factor: number): View {
  const zoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, view.zoom * factor));
  const anchorImage = screenToImage(screenAnchor, view);
  const base = fittedRect(view.container, view.imageAspect);
  const width = base.width * zoom;
  const height = base.height * zoom;
  // Solve for pan so that anchorImage maps back to screenAnchor at the new zoom.
  const panX = screenAnchor.x - (base.x + anchorImage.x * width);
  const panY = screenAnchor.y - (base.y + anchorImage.y * height);
  return { ...view, zoom, panX, panY };
}

export interface Calibration {
  /** Real-world width of the full map image in metres. Must be positive. */
  widthMetres: number;
  /** Real-world height of the full map image in metres. Must be positive. */
  heightMetres: number;
}

/** Distance in metres between two normalized points. Corrects for the map's aspect ratio. */
export function distanceMetres(a: Point, b: Point, cal: Calibration): number {
  const dx = (b.x - a.x) * cal.widthMetres;
  const dy = (b.y - a.y) * cal.heightMetres;
  return Math.hypot(dx, dy);
}

export function isValidCalibration(cal: Calibration): boolean {
  return Number.isFinite(cal.widthMetres) && Number.isFinite(cal.heightMetres) && cal.widthMetres > 0 && cal.heightMetres > 0;
}

/** Rounds an image point to a fixed precision so stored coordinates stay stable across saves. */
export function roundPoint(p: Point, digits = 6): Point {
  const f = 10 ** digits;
  return { x: Math.round(p.x * f) / f, y: Math.round(p.y * f) / f };
}

export function clamp01(p: Point): Point {
  return { x: Math.min(1, Math.max(0, p.x)), y: Math.min(1, Math.max(0, p.y)) };
}
