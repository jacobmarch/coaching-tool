// Rasterises a sheet to PNG bytes in the webview. Only the browser can rasterise SVG, so this is the
// one place that needs a canvas. The pixel size is fixed so every export matches the preview.

export const PNG_WIDTH = 2560;
export const PNG_HEIGHT = 1440;

/** Draws an SVG document onto a canvas and returns PNG bytes. Rejects if the image cannot load. */
export async function svgToPngBytes(svg: string, width = PNG_WIDTH, height = PNG_HEIGHT): Promise<Uint8Array> {
  const url = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  const img = new Image();
  img.decoding = "sync";
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject(new Error("The sheet could not be drawn."));
    img.src = url;
  });
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("This window cannot draw images.");
  ctx.drawImage(img, 0, 0, width, height);
  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("The image could not be encoded."))), "image/png");
  });
  return new Uint8Array(await blob.arrayBuffer());
}
