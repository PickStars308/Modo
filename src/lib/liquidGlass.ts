export interface GlassMaps {
  displacement: string;
  highlight: string;
  scale: number;
  /** Radial "magnifier" map; only built for surfaces that ask for it. */
  zoom?: string;
  /** feDisplacementMap scale (px) for the zoom map. */
  zoomScale?: number;
}

const cache = new Map<string, GlassMaps>();
const samples = 160;

export function glassMaps(width: number, height: number, radius: number, withZoom = false): GlassMaps | undefined {
  const rounded = Math.min(Math.max(1, radius), width / 2, height / 2);
  const key = `${width}:${height}:${rounded}:${withZoom ? 1 : 0}`;
  const existing = cache.get(key);
  if (existing) return existing;
  const surface = document.createElement('canvas');
  const step = Math.min(1, 960 / width, 480 / height);
  surface.width = Math.max(1, Math.round(width * step));
  surface.height = Math.max(1, Math.round(height * step));
  const ctx = surface.getContext('2d');
  if (!ctx) return;

  const bezel = Math.min(64, height * .39, rounded * .98);
  const thickness = bezel * 1.58;
  const maxShift = Math.max(1, Math.min(64, bezel * 1.35));
  const offsets = Array.from({ length: samples + 1 }, (_, index) => {
    // A convex fourth-root profile reaches the flat interior with zero slope.
    const u = Math.max(.005, index / samples);
    const slope = (1 - u) ** 3 / Math.pow(1 - (1 - u) ** 4, .75);
    const incident = Math.atan(slope * thickness / bezel);
    const refracted = Math.asin(Math.sin(incident) / 1.5);
    return Math.min(maxShift, thickness * Math.tan(incident - refracted));
  });

  const halfWidth = width / 2;
  const halfHeight = height / 2;
  const displacement = ctx.createImageData(surface.width, surface.height);
  const highlight = ctx.createImageData(surface.width, surface.height);
  for (let row = 0; row < surface.height; row++) {
    const y = (row + .5) * height / surface.height - halfHeight;
    const qy = Math.abs(y) - (halfHeight - rounded);
    for (let column = 0; column < surface.width; column++) {
      const x = (column + .5) * width / surface.width - halfWidth;
      const qx = Math.abs(x) - (halfWidth - rounded);
      const cornerX = Math.max(0, qx);
      const cornerY = Math.max(0, qy);
      const corner = Math.hypot(cornerX, cornerY);
      const depth = rounded - corner - Math.min(Math.max(qx, qy), 0);
      const i = (row * surface.width + column) * 4;
      displacement.data[i] = displacement.data[i + 1] = displacement.data[i + 2] = 128;
      displacement.data[i + 3] = 255;
      if (depth < 0 || depth >= bezel) continue;

      const nx = Math.sign(x) * (corner ? cornerX / corner : Number(qx >= qy));
      const ny = Math.sign(y) * (corner ? cornerY / corner : Number(qy > qx));
      const fraction = depth / bezel * samples;
      const lower = Math.floor(fraction);
      const shift = (offsets[lower] + (offsets[lower + 1] - offsets[lower]) * (fraction - lower)) * Math.min(1, depth / 1.4);
      displacement.data[i] = 255 * (.5 - nx * shift / (2 * maxShift));
      displacement.data[i + 1] = 255 * (.5 - ny * shift / (2 * maxShift));

      const rim = Math.exp(-depth / Math.max(1.25, bezel * .23));
      const facingLight = Math.max(0, nx * -.52 + ny * -.85);
      highlight.data[i] = highlight.data[i + 1] = highlight.data[i + 2] = 255;
      highlight.data[i + 3] = 255 * rim * (.06 + .44 * facingLight ** 2);
    }
  }
  ctx.putImageData(displacement, 0, 0);
  const displacementUrl = surface.toDataURL();
  ctx.putImageData(highlight, 0, 0);
  const highlightUrl = surface.toDataURL();

  let zoomUrl: string | undefined;
  let zoomScale: number | undefined;
  if (withZoom) {
    // Second displacement map: a radial "magnifier" that pulls each sample toward
    // the centre, so the backdrop behind the panel appears enlarged. The edge map
    // bends light at the bezel, this one changes magnification across the surface.
    const magnification = 1.16;
    const pull = 1 - 1 / magnification;
    const maxRadius = Math.hypot(halfWidth, halfHeight);
    const zoom = ctx.createImageData(surface.width, surface.height);
    for (let row = 0; row < surface.height; row++) {
      const y = (row + .5) * height / surface.height - halfHeight;
      for (let column = 0; column < surface.width; column++) {
        const x = (column + .5) * width / surface.width - halfWidth;
        const i = (row * surface.width + column) * 4;
        zoom.data[i] = 255 * (.5 - x / maxRadius * pull);
        zoom.data[i + 1] = 255 * (.5 - y / maxRadius * pull);
        zoom.data[i + 2] = 128;
        zoom.data[i + 3] = 255;
      }
    }
    ctx.putImageData(zoom, 0, 0);
    zoomUrl = surface.toDataURL();
    zoomScale = maxRadius;
  }

  const maps = { displacement: displacementUrl, highlight: highlightUrl, scale: 2 * maxShift, zoom: zoomUrl, zoomScale };
  if (cache.size >= 16) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
  cache.set(key, maps);
  return maps;
}
