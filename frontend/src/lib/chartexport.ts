// Chart PNG export: the SVG is rasterised in the browser at its viewBox size,
// with a 2x pixel ratio for print-quality output. Nothing is sent to the backend.

export interface PixelSize {
  width: number;
  height: number;
}

export function svgPixelSize(viewBox: string | null, fallback: PixelSize = { width: 620, height: 210 }): PixelSize {
  if (!viewBox) return fallback;
  const parts = viewBox.trim().split(/\s+/).map(Number);
  if (parts.length !== 4 || parts.some((value) => !Number.isFinite(value))) return fallback;
  const width = Math.round(Math.abs(parts[2]));
  const height = Math.round(Math.abs(parts[3]));
  if (width <= 0 || height <= 0) return fallback;
  return { width, height };
}

export function scaleSize(size: PixelSize, scale = 2): PixelSize {
  return { width: Math.round(size.width * scale), height: Math.round(size.height * scale) };
}

export function chartPngName(path: string, title: string): string {
  const stem = (path.split("/").pop() ?? "chart").replace(/\.[^.]+$/, "") || "chart";
  const safe = title.trim().replace(/[\\/:*?"<>|]+/g, "-").replace(/\s+/g, " ") || stem;
  return `${safe}.png`;
}

export async function exportChartPng(svg: SVGSVGElement, filename: string, scale = 2): Promise<number> {
  const size = svgPixelSize(svg.getAttribute("viewBox"));
  const target = scaleSize(size, scale);
  const xml = new XMLSerializer().serializeToString(svg);
  const blob = new Blob([xml], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  try {
    const image = await loadImage(url);
    const canvas = document.createElement("canvas");
    canvas.width = target.width;
    canvas.height = target.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("canvas unavailable");
    context.fillStyle = "#ffffff";
    context.fillRect(0, 0, target.width, target.height);
    context.drawImage(image, 0, 0, target.width, target.height);
    const png = await canvasBlob(canvas);
    const pngUrl = URL.createObjectURL(png);
    try {
      const anchor = document.createElement("a");
      anchor.href = pngUrl;
      anchor.download = filename;
      anchor.click();
    } finally {
      setTimeout(() => URL.revokeObjectURL(pngUrl), 1000);
    }
    return png.size;
  } finally {
    URL.revokeObjectURL(url);
  }
}

function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("chart SVG could not be rasterised"));
    image.src = url;
  });
}

function canvasBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new Error("canvas export failed"))),
      "image/png",
    );
  });
}
