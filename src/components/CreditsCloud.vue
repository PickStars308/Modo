<script setup lang="ts">
/**
 * 3D 词云：把鸣谢名单堆成一个立体的「MODO」。
 *
 * 无第三方依赖，纯 canvas 2D 做投影——这样 APK 里不用背 three.js：
 * 1. 先用离屏 canvas 把 `headline` 栅格化，按像素采样得到文字形状的锚点；
 * 2. 每个词随机落在某个锚点上，z 轴随机分布在 ±depth 内，形成有厚度的体积；
 * 3. 每帧按 yaw / pitch 旋转、按透视缩放绘制，远端的词更小更淡。
 *
 * 交互：按住拖动自由旋转（带抛投惯性、松手后缓慢自转）、滚轮缩放、点词开链接。
 */
import { onBeforeUnmount, onMounted, ref } from "vue";

export type CloudWord = {
  text: string;
  url?: string;
  /** 基础权重，越大越容易出现在云里。 */
  weight?: number;
  /** 相对字号，1 = 基准字号。 */
  scale?: number;
  color: string;
};

const props = withDefaults(
  defineProps<{
    words: CloudWord[];
    headline?: string;
  }>(),
  { headline: "MODO" },
);

const emit = defineEmits<{ open: [url: string] }>();

type Sprite = { canvas: HTMLCanvasElement; w: number; h: number; tw: number; th: number };
type Item = {
  x: number;
  y: number;
  z: number;
  sprite: Sprite;
  word: CloudWord;
  alpha: number;
  /** 竖排：沿字母的竖笔画走，横笔画里才用横排。 */
  vertical: boolean;
};
type Projected = { item: Item; x: number; y: number; k: number; depth: number };

const host = ref<HTMLDivElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);

const FONT_STACK = '"PingFang SC","Hiragino Sans GB","Microsoft YaHei","Segoe UI",sans-serif';
const HEADLINE_FONT = '"Arial Black","Segoe UI Black","Helvetica Neue",Arial,sans-serif';
const FALLBACK_COLORS = ["#5eead4", "#f9a8d4", "#a5b4fc", "#fcd34d", "#93c5fd"];
const IDLE_DELAY = 2600;

let ctx: CanvasRenderingContext2D | null = null;
let dpr = 1;
let cssW = 0;
let cssH = 0;
let items: Item[] = [];
let projected: Projected[] = [];

let yaw = -0.2;
let pitch = 0.06;
let yawVelocity = 0;
let pitchVelocity = 0;
let zoom = 1;
/** 场景在 z 轴上的半厚度，用来做远近浓淡。 */
let depthSpan = 60;

let dragging = false;
let pointerId: number | null = null;
let lastX = 0;
let lastY = 0;
let travel = 0;
let lastActive = 0;

let frame = 0;
let resizeObserver: ResizeObserver | null = null;
let sprites = new Map<string, Sprite>();
let reduceMotion = false;

function spriteFor(text: string, size: number, color: string, vertical = false): Sprite {
  const key = `${text}|${size}|${color}|${vertical ? "v" : "h"}`;
  const cached = sprites.get(key);
  if (cached) return cached;

  const measure = document.createElement("canvas").getContext("2d");
  const font = `700 ${size}px ${FONT_STACK}`;
  if (measure) measure.font = font;

  const chars = [...text];
  const lineWidth = Math.ceil(measure?.measureText(text).width ?? size * text.length);

    const width = vertical ? Math.ceil(size * 1.2) : lineWidth;
  const height = vertical ? Math.ceil(size * 1.12 * chars.length) : Math.ceil(size * 1.28);
  const pad = Math.max(1, Math.round(size * 0.12));

  const surface = document.createElement("canvas");
  surface.width = Math.ceil((width + pad * 2) * dpr);
  surface.height = Math.ceil((height + pad * 2) * dpr);

  const paint = surface.getContext("2d");
  if (paint) {
    paint.setTransform(dpr, 0, 0, dpr, 0, 0);
    paint.font = font;
    paint.textAlign = "center";
    paint.textBaseline = "middle";
    paint.fillStyle = color;
    paint.shadowColor = color;
    paint.shadowBlur = size * 0.18;
    paint.globalAlpha = 1;

    if (vertical) {
      const centre = (width + pad * 2) / 2;
      chars.forEach((char, index) => {
        paint.fillText(char, centre, pad + size * 1.12 * (index + 0.5));
      });
    } else {
      paint.fillText(text, (width + pad * 2) / 2, (height + pad * 2) / 2);
    }
  }

  const sprite = { canvas: surface, w: width + pad * 2, h: height + pad * 2, tw: width, th: height };
  sprites.set(key, sprite);
  return sprite;
}

/** 把标题文字栅格化后采样成锚点（坐标已相对画布中心），并留下像素遮罩给排布用。 */
function sampleAnchors(): {
  anchors: Array<{ x: number; y: number }>;
  size: number;
  mask: Uint8ClampedArray;
  width: number;
  height: number;
  surface: HTMLCanvasElement;
} {
  const width = Math.max(2, Math.round(cssW));
  const height = Math.max(2, Math.round(cssH));

  const surface = document.createElement("canvas");
  surface.width = width;
  surface.height = height;

  const paint = surface.getContext("2d");
  if (!paint) {
    return { anchors: [], size: 0, mask: new Uint8ClampedArray(0), width, height, surface };
  }

  let low = 8;
  let high = Math.max(64, height * 4);
  for (let i = 0; i < 34; i += 1) {
    const mid = (low + high) / 2;
    paint.font = `900 ${mid}px ${HEADLINE_FONT}`;
    if (paint.measureText(props.headline).width <= width * 0.9) low = mid;
    else high = mid;
  }

  const size = Math.max(8, Math.floor(low));
    const stretchY = Math.min(1.45, Math.max(1, (height * 0.86) / (size * 0.74)));

  paint.save();
  paint.translate(0, height / 2);
  paint.scale(1, stretchY);
  paint.translate(0, -height / 2);
  paint.font = `900 ${size}px ${HEADLINE_FONT}`;
  paint.textAlign = "center";
  paint.textBaseline = "middle";
  paint.lineJoin = "round";
  paint.lineWidth = Math.max(1, size * 0.06);
  paint.fillStyle = "#fff";
  paint.strokeStyle = "#fff";
  paint.strokeText(props.headline, width / 2, height / 2);
  paint.fillText(props.headline, width / 2, height / 2);
  paint.restore();

  const data = paint.getImageData(0, 0, width, height).data;
  const step = Math.max(3, Math.round(Math.min(width, height) / 80));
  const anchors: Array<{ x: number; y: number }> = [];

  for (let y = 0; y < height; y += step) {
    for (let x = 0; x < width; x += step) {
      if (data[(y * width + x) * 4 + 3] > 120) anchors.push({ x: x - width / 2, y: y - height / 2 });
    }
  }

  return { anchors, size: size, mask: data, width, height, surface };
}

function buildScene(): void {
  sprites = new Map();
  items = [];
  projected = [];

  const { anchors, size: headlineSize, mask, width, height } = sampleAnchors();
  const pool = props.words.filter((word) => word.text);
  if (anchors.length === 0 || pool.length === 0) return;

    const base = Math.max(5, Math.min(8, Math.round(headlineSize * 0.042)));
  const depth = headlineSize * 0.12;
  depthSpan = depth;

  const counts = new Map<string, number>();
  const weights = pool.map((word) => Math.max(0.4, word.weight ?? 1));

  const pick = (): CloudWord => {
    const scores = weights.map((weight, i) => weight / (1 + (counts.get(pool[i].text) ?? 0) * 0.6));
    const sum = scores.reduce((total, score) => total + score, 0);
    let roll = Math.random() * sum;

    for (let i = 0; i < pool.length; i += 1) {
      roll -= scores[i];
      if (roll <= 0) return pool[i];
    }

    return pool[pool.length - 1];
  };

    const cell = 2;
  const cols = Math.ceil(width / cell);
  const rows = Math.ceil(height / cell);
  const grid = new Uint8Array(cols * rows);

  const insideMask = (x: number, y: number): boolean => {
    const ix = x | 0;
    const iy = y | 0;
    if (ix < 0 || iy < 0 || ix >= width || iy >= height) return false;
    return mask[(iy * width + ix) * 4 + 3] > 110;
  };

  /** 沿着 x / y 方向量一段笔画有多长，用来决定词是横排还是竖排。 */
  const runLength = (px: number, py: number, dx: number, dy: number): number => {
    let length = 0;
    let x = px;
    let y = py;

    while (length < 400) {
      x += dx;
      y += dy;
      if (!insideMask(x, y)) break;
      length += 1;
    }

    return length;
  };

  const place = (sprite: Sprite, cx: number, cy: number, vertical: boolean): boolean => {
    const w = vertical ? sprite.th : sprite.tw;
    const h = vertical ? sprite.tw : sprite.th;
    const left = cx - w / 2;
    const top = cy - h / 2;
    if (left < 0 || top < 0 || left + w > width || top + h > height) return false;

        const samples: Array<[number, number]> = vertical
      ? [
          [0.5, 0.05],
          [0.5, 0.5],
          [0.5, 0.95],
          [0.05, 0.5],
          [0.95, 0.5],
        ]
      : [
          [0.05, 0.5],
          [0.5, 0.5],
          [0.95, 0.5],
          [0.5, 0.05],
          [0.5, 0.95],
        ];
    for (const [fx, fy] of samples) {
      if (!insideMask(left + w * fx, top + h * fy)) return false;
    }

    const gx0 = Math.max(0, Math.floor(left / cell));
    const gx1 = Math.min(cols - 1, Math.floor((left + w) / cell));
    const gy0 = Math.max(0, Math.floor(top / cell));
    const gy1 = Math.min(rows - 1, Math.floor((top + h) / cell));

        const layers = 2;
    for (let gy = gy0; gy <= gy1; gy += 1) {
      for (let gx = gx0; gx <= gx1; gx += 1) {
        if (grid[gy * cols + gx] >= layers) return false;
      }
    }

    for (let gy = gy0; gy <= gy1; gy += 1) {
      for (let gx = gx0; gx <= gx1; gx += 1) grid[gy * cols + gx] += 1;
    }

    return true;
  };

  const limit = Math.min(1100, Math.max(200, Math.round(anchors.length * 0.9)));
  const tiers = [1, 0.9, 0.8, 0.7, 0.6, 0.5];
  let placed = 0;

  for (const tier of tiers) {
    if (placed >= limit) break;

    for (let attempt = 0; attempt < 4000 && placed < limit; attempt += 1) {
      const anchor = anchors[(Math.random() * anchors.length) | 0];
      const word = pick();

      let size = Math.max(
        5,
        Math.round(base * tier * (word.scale ?? 1) * (0.94 + Math.random() * 0.14)),
      );
      const color = word.color || FALLBACK_COLORS[placed % FALLBACK_COLORS.length];

      const px = anchor.x + width / 2;
      const py = anchor.y + height / 2;
      const horizontalRun = runLength(px, py, 1, 0) + runLength(px, py, -1, 0);
      const verticalRun = runLength(px, py, 0, 1) + runLength(px, py, 0, -1);
      const vertical = verticalRun > horizontalRun * 99;

      let sprite = spriteFor(word.text, size, color, vertical);

            const available = (vertical ? verticalRun : horizontalRun) * 0.92;
      const span = vertical ? sprite.th : sprite.tw;

      if (span > available) {
        const shrunk = Math.floor((size * available) / span);
        if (shrunk < 5) continue;
        size = shrunk;
        sprite = spriteFor(word.text, size, color, vertical);
      }

      if (!place(sprite, px, py, vertical)) continue;

      counts.set(word.text, (counts.get(word.text) ?? 0) + 1);
      items.push({
        x: anchor.x,
        y: anchor.y,
        z: (Math.random() * 2 - 1) * depth * (0.3 + Math.random() * 0.7),
        sprite,
        word,
        alpha: 0.85 + Math.random() * 0.15,
        vertical,
      });
      placed += 1;
    }
  }
}

function resize(): void {
  const element = host.value;
  const surface = canvas.value;
  if (!element || !surface) return;

  const rect = element.getBoundingClientRect();
  const nextW = Math.max(2, Math.round(rect.width));
  const nextH = Math.max(2, Math.round(rect.height));
  if (nextW === cssW && nextH === cssH && items.length > 0) return;

  cssW = nextW;
  cssH = nextH;
  dpr = Math.min(window.devicePixelRatio || 1, 2);

  surface.width = Math.round(cssW * dpr);
  surface.height = Math.round(cssH * dpr);
  ctx = surface.getContext("2d");
  if (!ctx) return;

  buildScene();
}

function project(item: Item, cosY: number, sinY: number, cosP: number, sinP: number): Projected | null {
  const x1 = item.x * cosY - item.z * sinY;
  const z1 = item.x * sinY + item.z * cosY;
  const y1 = item.y * cosP - z1 * sinP;
  const z2 = item.y * sinP + z1 * cosP;

  const distance = (Math.min(cssW, cssH) * 1.9) / zoom;
  const focal = distance;
  const zc = z2 + distance;
  if (zc < 40) return null;

  const k = focal / zc;
  return {
    item,
    x: cssW / 2 + x1 * k,
    y: cssH / 2 + y1 * k,
    k,
    depth: z2,
  };
}

function draw(): void {
  const surface = ctx;
  if (!surface) return;

  surface.setTransform(dpr, 0, 0, dpr, 0, 0);
  surface.clearRect(0, 0, cssW, cssH);

  const cosY = Math.cos(yaw);
  const sinY = Math.sin(yaw);
  const cosP = Math.cos(pitch);
  const sinP = Math.sin(pitch);

  const list: Projected[] = [];
  for (const item of items) {
    const point = project(item, cosY, sinY, cosP, sinP);
    if (point) list.push(point);
  }

    list.sort((a, b) => b.depth - a.depth);
  projected = list;

  const span = Math.max(1, depthSpan);

  for (const point of list) {
    const { item, k } = point;
    const scale = item.sprite.w * k;
    const height = item.sprite.h * k;
    const reach = Math.max(scale, height);
    if (point.x + reach < 0 || point.x - reach > cssW) continue;
    if (point.y + reach < 0 || point.y - reach > cssH) continue;

    const nearness = Math.min(1, Math.max(0, 0.5 - point.depth / (span * 2)));
    surface.globalAlpha = Math.min(1, item.alpha * (0.45 + nearness * 0.7));

    surface.drawImage(
      item.sprite.canvas,
      point.x - scale / 2,
      point.y - height / 2,
      scale,
      height,
    );
  }

  surface.globalAlpha = 1;
}

function step(now: number): void {
  frame = requestAnimationFrame(step);

  if (document.hidden) return;

  if (!dragging) {
    yaw += yawVelocity;
    pitch += pitchVelocity;
    yawVelocity *= 0.93;
    pitchVelocity *= 0.93;

    if (Math.abs(yawVelocity) < 0.0002) yawVelocity = 0;
    if (Math.abs(pitchVelocity) < 0.0002) pitchVelocity = 0;

    if (!reduceMotion && yawVelocity === 0 && pitchVelocity === 0 && now - lastActive > IDLE_DELAY) {
      yaw += 0.0026;
    }

    pitch = Math.min(0.72, Math.max(-0.72, pitch));
  }

  draw();
}

function findAt(clientX: number, clientY: number): Item | null {
  const surface = canvas.value;
  if (!surface) return null;

  const rect = surface.getBoundingClientRect();
  const x = clientX - rect.left;
  const y = clientY - rect.top;

  let best: Item | null = null;
  let bestDepth = -Infinity;

  for (const point of projected) {
    if (!point.item.word.url) continue;

    const halfW = Math.max(10, (point.item.sprite.tw * point.k) / 2);
    const halfH = Math.max(10, (point.item.sprite.th * point.k) / 2);

    if (Math.abs(x - point.x) > halfW || Math.abs(y - point.y) > halfH) continue;
        if (point.depth > bestDepth) {
      bestDepth = point.depth;
      best = point.item;
    }
  }

  return best;
}

function onPointerDown(event: PointerEvent): void {
  if (event.pointerType === "mouse" && event.button !== 0) return;
  if (pointerId !== null) return;

  pointerId = event.pointerId;
  dragging = true;
  travel = 0;
  lastX = event.clientX;
  lastY = event.clientY;
  lastActive = performance.now();
  yawVelocity = 0;
  pitchVelocity = 0;

  canvas.value?.setPointerCapture(event.pointerId);
}

function onPointerMove(event: PointerEvent): void {
  if (event.pointerId !== pointerId || !dragging) {
    const hovered = findAt(event.clientX, event.clientY);
    if (canvas.value) canvas.value.style.cursor = hovered ? "pointer" : "grab";
    return;
  }

  const dx = event.clientX - lastX;
  const dy = event.clientY - lastY;

  lastX = event.clientX;
  lastY = event.clientY;
  travel += Math.abs(dx) + Math.abs(dy);

  yaw += dx * 0.0072;
  pitch = Math.min(0.72, Math.max(-0.72, pitch + dy * 0.0058));

  yawVelocity = dx * 0.0016;
  pitchVelocity = dy * 0.0009;

  lastActive = performance.now();
  if (canvas.value) canvas.value.style.cursor = "grabbing";
}

function finish(event: PointerEvent): void {
  if (event.pointerId !== pointerId) return;

  const element = canvas.value;
  pointerId = null;
  dragging = false;

  if (element?.hasPointerCapture(event.pointerId)) element.releasePointerCapture(event.pointerId);
  lastActive = performance.now();

  if (travel < 8) {
    yawVelocity = 0;
    pitchVelocity = 0;

    const hitWord = findAt(event.clientX, event.clientY)?.word;
    if (hitWord?.url) emit("open", hitWord.url);
  }

  if (element) element.style.cursor = "grab";
}

function onPointerCancel(event: PointerEvent): void {
  if (event.pointerId !== pointerId) return;

  const element = canvas.value;
  pointerId = null;
  dragging = false;
  yawVelocity = 0;
  pitchVelocity = 0;

  if (element?.hasPointerCapture(event.pointerId)) element.releasePointerCapture(event.pointerId);
}

function onWheel(event: WheelEvent): void {
  event.preventDefault();
  zoom = Math.min(2.4, Math.max(0.62, zoom * (event.deltaY > 0 ? 0.92 : 1.08)));
  lastActive = performance.now();
}

onMounted(() => {
  reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  const element = host.value;
  if (element) {
    resizeObserver = new ResizeObserver(() => resize());
    resizeObserver.observe(element);
  }

  resize();
  frame = requestAnimationFrame(step);
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  resizeObserver = null;
  cancelAnimationFrame(frame);
  sprites.clear();
  items = [];
  projected = [];
});
</script>

<template>
  <div ref="host" class="relative h-[240px] w-full overflow-hidden sm:h-[320px]">
    <canvas
      ref="canvas"
      class="block h-full w-full cursor-grab touch-none select-none"
      role="img"
      :aria-label="`${headline} 立体词云，可拖动旋转`"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="finish"
      @pointercancel="onPointerCancel"
      @lostpointercapture="onPointerCancel"
      @wheel="onWheel"
    />
  </div>
</template>