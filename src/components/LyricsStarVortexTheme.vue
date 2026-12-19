<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

/**
 * 星涡：漩涡状笔触铺满夜空，再叠一层沿流场漂移的光尘。
 *
 * 分两层画：底层是画完就不动的"油画"（静态 canvas，交给合成器缓存），
 * 上层才是每帧重绘的流动层。所以静止画面几乎不耗 CPU，只有光尘在动；
 * 光斑也全部走缓存的精灵贴图，避免每帧创建径向渐变。
 */

const props = defineProps<{
  lines?: { time: number; text: string }[];
  active?: number;
  time?: number;
  trackDuration?: number;
  title?: string;
  artist?: string;
  backgroundOnly?: boolean;
  preview?: boolean;
  /** HomeView 对每个主题都会传；声明出来，别让它作为 DOM 属性漏到根节点。 */
  playing?: boolean;
  analyser?: AnalyserNode | null;
  /** 外发光颜色（取消发光时是 undefined）。 */
  glowColor?: string | null;
  /** 逐字发光 / 整句发光。 */
  glowPerCharacter?: boolean;
}>();


const paint = ref<HTMLCanvasElement>();
const fx = ref<HTMLCanvasElement>();
const lyricsLayer = ref<HTMLCanvasElement>();
/** 油画 + 光尘包在一层里，换画面时整层往上滚。 */
const sceneWrap = ref<HTMLDivElement>();
/** 上一幅画的快照：换画面时它放大着掠过镜头并淡出。 */
const leaving = ref<HTMLCanvasElement>();

type Stroke =
  | { kind: 'curve'; x1: number; y1: number; x2: number; y2: number; cx: number; cy: number; w: number; c: string; a: number }
  | { kind: 'arc'; cx: number; cy: number; r: number; a0: number; a1: number; w: number; c: string; a: number }
  | { kind: 'glow'; x: number; y: number; r: number; c: string; a: number }
  | { kind: 'dot'; x: number; y: number; r: number; c: string; a: number }
  | { kind: 'moon'; x: number; y: number; r: number };

interface Swirl { x: number; y: number; r: number; dir: number }
interface Star { x: number; y: number; r: number; phase: number; speed: number }
interface Particle { x: number; y: number; len: number; speed: number; color: number; phase: number }
interface Mote { x: number; y: number; z: number; r: number; alpha: number; phase: number }

const TAU = Math.PI * 2;
const BLUES = ['#0a1840', '#0e2454', '#132f66', '#193d78', '#204c8c', '#2a5ea0', '#3a74b4', '#4f8cc6', '#6aa6d8', '#8cc0e4'];
const NIGHT_PALETTES = [
  BLUES,
  ['#07262e', '#0a313a', '#0e3d48', '#124953', '#16575f', '#1b666e', '#22787f', '#2b8c93', '#3aa2a8', '#55bcc0'],
  ['#150d38', '#1d1348', '#251a58', '#2e2168', '#382978', '#44338a', '#51409e', '#6050b2', '#7262c6', '#8779d8'],
];
const PALES = ['#b6d8ee', '#d6ebf6', '#eef4f0'];
const YELLOWS = ['#f6e6a2', '#f2cf6a', '#e9b64a', '#fbf3c9', '#f8ecb4'];
const TREES = ['#040d08', '#07150c', '#0b1e12', '#102a18', '#173a22'];
const GROUNDS = ['#0a162e', '#0e1d38', '#132744'];
const HILLS = ['#152647', '#1b3157', '#223d65'];
const FLOW_COLORS = ['#12305f', '#173c70', '#1e4a82', '#265a96', '#3170ac', '#438ac4', '#5ba0d4', '#7fb9e0', '#a8d2ea', '#f0d27a'];

let paintCtx: CanvasRenderingContext2D | null = null;
let fxCtx: CanvasRenderingContext2D | null = null;
let lyricCtx: CanvasRenderingContext2D | null = null;
let leavingCtx: CanvasRenderingContext2D | null = null;
let width = 0;
let height = 0;
// 歌词按视口尺寸投影；背景画布只在建好时定尺寸，窗口变化只是拉伸，不重新生成笔触。
let viewWidth = 0;
let viewHeight = 0;
let ratio = 1;
// 歌词是细笔触 + 小字，背景的像素预算在手机上会把 ratio 压到 1，字就发虚。
// 歌词层单独按设备像素比渲染（最多 x3），背景仍走 themePixelRatio 的预算。
let lyricRatio = 1;
let horizon = 0;
/** 手机/缩略图的降档系数：笔触数量按它缩，画布像素走统一预算。 */
let density = 1;
let ready = false;

let strokes: Stroke[] = [];
let drawn = 0;
let swirls: Swirl[] = [];
let stars: Star[] = [];
let particles: Particle[] = [];
let motes: Mote[] = [];
let buckets: number[][] = [];
let glowSprite: HTMLCanvasElement | null = null;
let moon = { x: 0, y: 0, r: 0 };
let resizeObserver: ResizeObserver | undefined;
let resizeTimer: number | undefined;
let elapsed = 0;
let lastFrame = 0;
// 场景按行号来：换一行就是另一幅画（配色、旋涡、月亮、柏树位置都换）
let sceneLine = -1;
let scenePalette = 0;
let sceneCypressRight = false;
const SCENE_DOLLY_MS = 900;
// 运镜（参考"穿行"主题）：相机沿 Z 一直往前飞。
const SCENE_PERSPECTIVE = 1100;
const SCENE_DEPTH = 2400;       // 光尘飞过头后绕回的深度范围
const LYRIC_SPACING = 520;      // 相邻两句在 Z 上的距离（同"穿行"）
const LYRIC_PERSPECTIVE = 650;  // 歌词的透视长度（同"穿行"）
let scrolling = false;
let scrollStart = 0;

const motion = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : undefined;

// 场景用可播种的随机数：同一行号永远画出同一幅画，换一行就换一幅。
let random: () => number = Math.random;
function seedRandom(seed: number): void {
  let state = (seed >>> 0) || 1;
  random = () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
const pick = <T,>(list: T[]): T => list[(random() * list.length) | 0];
const rnd = (min: number, max: number): number => min + random() * (max - min);
const clamp = (value: number, min: number, max: number): number => (value < min ? min : value > max ? max : value);


function hash2(x: number, y: number): number {
  const value = Math.sin(x * 127.1 + y * 311.7) * 43758.5453;
  return value - Math.floor(value);
}

function noise(x: number, y: number): number {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const xf = x - xi;
  const yf = y - yi;
  const u = xf * xf * (3 - 2 * xf);
  const v = yf * yf * (3 - 2 * yf);
  const a = hash2(xi, yi);
  const b = hash2(xi + 1, yi);
  const c = hash2(xi, yi + 1);
  const d = hash2(xi + 1, yi + 1);
  return a * (1 - u) * (1 - v) + b * u * (1 - v) + c * (1 - u) * v + d * u * v;
}

function fbm(x: number, y: number): number {
  return noise(x, y) * 0.6 + noise(x * 2.1, y * 2.1) * 0.27 + noise(x * 4.3, y * 4.3) * 0.13;
}

/** 流场：两个旋涡 + 一点低频起伏。笔触和光尘都顺着它走。 */
function flowAngle(x: number, y: number): number {
  let vx = 0;
  let vy = 0;
  let total = 0;
  for (let i = 0; i < swirls.length; i += 1) {
    const swirl = swirls[i];
    const dx = x - swirl.x;
    const dy = (y - swirl.y) * 1.45;
    const distance = Math.sqrt(dx * dx + dy * dy);
    const weight = Math.exp(-distance / (swirl.r * 0.92));
    const angle = Math.atan2(dy, dx) + Math.PI * 0.5 * swirl.dir;
    vx += Math.cos(angle) * weight;
    vy += Math.sin(angle) * weight;
    total += weight;
  }
  const base = Math.sin(x * 0.011 + y * 0.018) * 1.4;
  const rest = Math.max(0, 1 - total);
  vx += Math.cos(base) * rest;
  vy += Math.sin(base) * rest;
  return Math.atan2(vy, vx);
}


function curve(x: number, y: number, angle: number, length: number, strokeWidth: number, color: string, alpha: number): void {
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const bend = rnd(-2.6, 2.6);
  strokes.push({
    kind: 'curve',
    x1: x - cos * length * 0.5, y1: y - sin * length * 0.5,
    x2: x + cos * length * 0.5, y2: y + sin * length * 0.5,
    cx: x - sin * bend, cy: y + cos * bend,
    w: strokeWidth, c: color, a: alpha,
  });
}

function arc(cx: number, cy: number, radius: number, from: number, to: number, strokeWidth: number, color: string, alpha: number): void {
  strokes.push({ kind: 'arc', cx, cy, r: radius, a0: from, a1: to, w: strokeWidth, c: color, a: alpha });
}

function skyColor(x: number, y: number): string {
  const t = clamp(y / horizon, 0, 1);
  const n = fbm(x * 0.0055, y * 0.0055);
  const value = 0.38 + t * 0.52 + (n - 0.5) * 0.55;
  const index = clamp(Math.round(value * (BLUES.length - 1)), 0, BLUES.length - 1);
  if (n > 0.8 && random() < 0.18) return pick(PALES);
  if (n < 0.1 && random() < 0.07) return pick(YELLOWS);
  return NIGHT_PALETTES[scenePalette][index];
}


function buildScene(): void {
  strokes = [];
  drawn = 0;
  const w = width;
  const h = height;
  const count = (value: number): number => Math.max(1, Math.round(value * density));

    const layers = [
    { step: 11.5, lenMin: 7, lenMax: 16, widMin: 2.2, widMax: 4, alpha: [0.52, 0.86] },
    { step: 8, lenMin: 5, lenMax: 11, widMin: 1.7, widMax: 3, alpha: [0.4, 0.68] },
  ];
  for (let index = 0; index < layers.length; index += 1) {
    const layer = layers[index];
    for (let y = -10; y < horizon; y += layer.step) {
      for (let x = -10; x < w + 10; x += layer.step) {
        const px = x + rnd(-layer.step * 0.45, layer.step * 0.45);
        const py = y + rnd(-layer.step * 0.45, layer.step * 0.45);
        if (py > horizon) continue;
        if (index === 1 && fbm(px * 0.006, py * 0.006) < 0.42) continue;
        curve(px, py, flowAngle(px, py) + rnd(-0.3, 0.3),
          rnd(layer.lenMin, layer.lenMax), rnd(layer.widMin, layer.widMax),
          skyColor(px, py), rnd(layer.alpha[0], layer.alpha[1]));
      }
    }
  }

    for (const swirl of swirls) {
    for (let i = 0; i < count(420); i += 1) {
      const angle = random() * TAU;
      const radius = Math.sqrt(random()) * swirl.r;
      const px = swirl.x + Math.cos(angle) * radius;
      const py = swirl.y + Math.sin(angle) * radius * 0.7;
      if (py > horizon) continue;
      const heading = flowAngle(px, py) + rnd(-0.22, 0.22);
      const warm = random() < 0.24;
      curve(px, py, heading, rnd(5, 13), rnd(1.6, 3),
        warm ? pick(YELLOWS) : pick(PALES), rnd(0.25, 0.6));
    }
  }

    for (let i = 0; i < count(760); i += 1) {
    curve(random() * w, horizon + rnd(-14, h * 0.08), rnd(-0.25, 0.25),
      rnd(9, 22), rnd(2.2, 4.2), pick(HILLS), rnd(0.55, 0.9));
  }
  for (let i = 0; i < count(1100); i += 1) {
    const py = horizon + h * 0.05 + random() * (h - horizon - h * 0.05);
    curve(random() * w, py, rnd(-0.3, 0.3), rnd(8, 20), rnd(2.2, 4), pick(GROUNDS), rnd(0.55, 0.9));
  }

  cypress(w, h);
  for (const star of stars) drawStar(star);
  drawMoon();
  village(w, h);
}

function cypress(w: number, h: number): void {
  const baseX = w * (sceneCypressRight ? 0.865 : 0.135);
  const bottomY = h * 1.02;
  const topY = h * 0.17;
  const total = Math.max(160, Math.round(1300 * density));
  for (let i = 0; i < total; i += 1) {
    const t = Math.pow(random(), 0.72);
    const y = bottomY - t * (bottomY - topY);
    const k = 1 - t;
    const half = w * (0.036 + k * 0.14) * (0.65 + random() * 0.55);
    const sway = Math.sin(t * 5.4) * w * 0.018;
    const x = baseX + sway + rnd(-half, half);
    const angle = -Math.PI * 0.5 + (x - baseX) / (w * 0.065) * 0.4 + rnd(-0.28, 0.28);
    const dark = random() < 0.96;
    curve(x, y, angle, rnd(5, 13), rnd(1.4, 3),
      dark ? (random() < 0.7 ? TREES[0] : TREES[1]) : '#2a5536', rnd(0.72, 1));
  }
}

function drawStar(star: Star): void {
  const total = Math.max(24, Math.round(90 * density));
  for (let i = 0; i < total; i += 1) {
    const angle = random() * TAU;
    const radius = star.r * (0.2 + Math.pow(random(), 1.8) * 1.7);
    const warm = radius < star.r * 1.5;
    arc(star.x, star.y, radius, angle, angle + rnd(0.04, 0.17), rnd(1.1, 2.3),
      warm ? pick(YELLOWS) : pick([PALES[0], PALES[1], '#e8f4fa']), rnd(0.28, 0.62));
  }
  strokes.push({ kind: 'glow', x: star.x, y: star.y, r: star.r * 3.4, c: '255,226,150', a: 0.42 });
  strokes.push({ kind: 'dot', x: star.x, y: star.y, r: star.r * 0.5, c: '#fffbe2', a: 0.95 });
}

function drawMoon(): void {
  strokes.push({ kind: 'glow', x: moon.x, y: moon.y, r: moon.r * 3.8, c: '255,214,130', a: 0.55 });
  const total = Math.max(26, Math.round(70 * density));
  for (let i = 0; i < total; i += 1) {
    const angle = random() * TAU;
    const radius = moon.r * (0.28 + Math.pow(random(), 1.4) * 2.8);
    arc(moon.x, moon.y, radius, angle, angle + rnd(0.2, 0.7), rnd(1.3, 2.6), pick(YELLOWS), rnd(0.3, 0.65));
  }
  strokes.push({ kind: 'moon', x: moon.x, y: moon.y, r: moon.r });
}

function village(w: number, h: number): void {
  const total = Math.max(6, Math.round(13 * density));
  for (let i = 0; i < total; i += 1) {
    const bx = w * (0.25 + random() * 0.6);
    const by = h * (0.79 + random() * 0.12);
    const bh = h * rnd(0.035, 0.06);
    const bw = bh * rnd(1.2, 1.8);
    curve(bx + bw * 0.5, by - bh * 0.5, 0, bw * 0.95, bh * 0.95, '#16294a', 0.95);
    for (let k = 0; k < 10; k += 1) {
      curve(bx + random() * bw, by - random() * bh, rnd(-0.5, 0.5),
        rnd(4, 9), rnd(1.2, 2.2), '#2a4570', rnd(0.5, 0.8));
    }
    for (let k = 0; k < 8; k += 1) {
      curve(bx + random() * bw, by - bh - random() * bh * 0.5, rnd(-0.8, 0.8),
        rnd(4, 9), rnd(1.6, 2.6), '#081226', rnd(0.7, 0.95));
    }
    if (random() < 0.85) {
            strokes.push({ kind: 'glow', x: bx + bw * 0.35, y: by - bh * 0.45, r: rnd(4, 7), c: '255,210,120', a: 0.5 });
      strokes.push({ kind: 'dot', x: bx + bw * 0.35, y: by - bh * 0.45, r: rnd(1.6, 2.6),
        c: random() < 0.7 ? '#ffd27a' : '#ffe9a8', a: rnd(0.85, 1) });
    }
  }

    const towerX = w * 0.54;
  for (let k = 0; k < 22; k += 1) {
    const t = random();
    const half = w * (0.032 - t * 0.012);
    curve(towerX + rnd(-half, half), h * 0.84 + t * h * 0.14, rnd(-0.2, 0.2),
      rnd(5, 11), rnd(1.8, 3), '#081226', rnd(0.7, 1));
  }
  for (let k = 0; k < 16; k += 1) {
    const t = random();
    const half = w * (0.017 - t * 0.007);
    curve(towerX + rnd(-half, half), h * 0.62 + t * h * 0.22, -Math.PI * 0.5 + rnd(-0.2, 0.2),
      rnd(5, 11), rnd(1.6, 2.6), '#081226', rnd(0.7, 1));
  }
}


const glowCache = new Map<string, HTMLCanvasElement>();

/** 按颜色缓存的径向光斑（固定 128px，绘制时缩放）。 */
function glowSpriteFor(rgb: string): HTMLCanvasElement | null {
  const cached = glowCache.get(rgb);
  if (cached) return cached;
  const size = 128;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  const gradient = ctx.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  gradient.addColorStop(0, `rgba(${rgb},1)`);
  gradient.addColorStop(0.5, `rgba(${rgb},0.3)`);
  gradient.addColorStop(1, `rgba(${rgb},0)`);
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, size, size);
  glowCache.set(rgb, canvas);
  return canvas;
}

function paintBatch(from: number, to: number): void {
  const ctx = paintCtx;
  if (!ctx || !strokes.length) return;
  const end = Math.min(to, strokes.length);
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  for (let i = from; i < end; i += 1) {
    const stroke = strokes[i];
    if (stroke.kind === 'glow') {
      const sprite = glowSpriteFor(stroke.c);
      if (sprite) {
        ctx.globalAlpha = stroke.a;
        ctx.drawImage(sprite, stroke.x - stroke.r, stroke.y - stroke.r, stroke.r * 2, stroke.r * 2);
      }
      continue;
    }
    if (stroke.kind === 'dot') {
      ctx.globalAlpha = stroke.a;
      ctx.fillStyle = stroke.c;
      ctx.beginPath();
      ctx.arc(stroke.x, stroke.y, stroke.r, 0, TAU);
      ctx.fill();
      continue;
    }
    if (stroke.kind === 'moon') {
            ctx.globalAlpha = 1;
      ctx.fillStyle = '#ffe9a4';
      ctx.beginPath();
      ctx.arc(stroke.x, stroke.y, stroke.r, -Math.PI * 0.5, Math.PI * 0.5, false);
      ctx.arc(stroke.x + stroke.r * 0.52, stroke.y, stroke.r * 0.9, Math.PI * 0.5, -Math.PI * 0.5, true);
      ctx.closePath();
      ctx.fill();
      continue;
    }
    if (stroke.kind === 'arc') {
      ctx.globalAlpha = stroke.a;
      ctx.strokeStyle = stroke.c;
      ctx.lineWidth = stroke.w;
      ctx.beginPath();
      ctx.arc(stroke.cx, stroke.cy, stroke.r, stroke.a0, stroke.a1);
      ctx.stroke();
      continue;
    }
    ctx.globalAlpha = stroke.a;
    ctx.strokeStyle = stroke.c;
    ctx.lineWidth = stroke.w;
    ctx.beginPath();
    ctx.moveTo(stroke.x1, stroke.y1);
    ctx.quadraticCurveTo(stroke.cx, stroke.cy, stroke.x2, stroke.y2);
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
  drawn = end;
}

function vignette(): void {
  const ctx = paintCtx;
  if (!ctx) return;
  const gradient = ctx.createRadialGradient(width * 0.5, height * 0.46, Math.min(width, height) * 0.3,
    width * 0.5, height * 0.5, Math.max(width, height) * 0.76);
  gradient.addColorStop(0, 'rgba(0,0,0,0)');
  gradient.addColorStop(1, 'rgba(0,0,0,0.42)');
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, width, height);
}


function flowStep(dt: number, time: number): void {
  const ctx = fxCtx;
  if (!ctx || !glowSprite) return;
  ctx.clearRect(0, 0, width, height);

  const safeHorizon = horizon - 8;
  for (let i = 0; i < buckets.length; i += 1) buckets[i].length = 0;

  for (const particle of particles) {
    const angle = flowAngle(particle.x, particle.y) + Math.sin(time * 0.7 + particle.phase) * 0.2;
    particle.x += Math.cos(angle) * particle.speed * dt;
    particle.y += Math.sin(angle) * particle.speed * dt;

    if (particle.x < -20) particle.x = width + 20;
    else if (particle.x > width + 20) particle.x = -20;
    if (particle.y < -20) particle.y = safeHorizon;
    else if (particle.y > safeHorizon) particle.y = rnd(0, safeHorizon * 0.5);
        if (particle.x < width * 0.195 && particle.y > height * 0.27) {
      particle.x = rnd(width * 0.23, width);
      particle.y = rnd(0, safeHorizon);
    }

    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const bucket = buckets[particle.color];
    bucket.push(particle.x, particle.y, particle.x - cos * particle.len, particle.y - sin * particle.len);
  }

    ctx.lineCap = 'round';
  for (let index = 0; index < buckets.length; index += 1) {
    const bucket = buckets[index];
    if (!bucket.length) continue;
    ctx.strokeStyle = FLOW_COLORS[index];
    ctx.globalAlpha = 0.32;
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    for (let i = 0; i < bucket.length; i += 4) {
      ctx.moveTo(bucket[i], bucket[i + 1]);
      ctx.lineTo(bucket[i + 2], bucket[i + 3]);
    }
    ctx.stroke();
  }
  ctx.globalAlpha = 1;

    ctx.globalCompositeOperation = 'lighter';
  for (const star of stars) {
    const pulse = 0.5 + 0.5 * Math.sin(time * star.speed + star.phase);
    const radius = star.r * (2.6 + pulse * 2.4);
    ctx.globalAlpha = 0.18 * pulse;
    ctx.drawImage(glowSprite, star.x - radius, star.y - radius, radius * 2, radius * 2);
  }
  const moonPulse = 0.5 + 0.5 * Math.sin(time * 0.45);
  const moonRadius = moon.r * (2.4 + moonPulse * 0.8);
  ctx.globalAlpha = 0.12 + 0.08 * moonPulse;
  ctx.drawImage(glowSprite, moon.x - moonRadius, moon.y - moonRadius, moonRadius * 2, moonRadius * 2);

  // 光尘有真的 Z：相机往前走（time 前进），它们迎面飞过来、散开、绕到远处重来。
  ctx.fillStyle = '#d2e8ff';
  // 相机往前走，空间里的光尘就迎面飞过来（不是光尘自己在飞）。
  const travel = lyricCamera;
  const lane = Math.max(width, height) * 0.62;
  for (const mote of motes) {
    const depth = ((mote.z - travel) % SCENE_DEPTH + SCENE_DEPTH) % SCENE_DEPTH;
    if (depth < 24) continue;
    const scale = SCENE_PERSPECTIVE / (SCENE_PERSPECTIVE + depth);
    const sx = width / 2 + (mote.x * lane - lyricOffsetX) * scale;
    const sy = height / 2 + (mote.y * lane - lyricOffsetY) * scale;
    if (sx < -20 || sx > width + 20 || sy < -20 || sy > height + 20) continue;
    const fade = Math.min(1, depth / 180, (SCENE_DEPTH - depth) / 520);
    ctx.globalAlpha = mote.alpha * fade * (0.65 + 0.35 * Math.sin(mote.phase + time * 1.4));
    ctx.beginPath();
    ctx.arc(sx, sy, Math.max(0.6, mote.r * scale * 2.2), 0, TAU);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';

  drawLyrics();
}


function layout(): void {
  const min = Math.min(width, height);
  horizon = height * (0.69 + random() * 0.055);
  swirls = [
    { x: width * (0.34 + random() * 0.2), y: height * (0.24 + random() * 0.16), r: min * (0.26 + random() * 0.12), dir: random() < 0.5 ? 1 : -1 },
    { x: width * (0.58 + random() * 0.26), y: height * (0.34 + random() * 0.18), r: min * (0.1 + random() * 0.09), dir: random() < 0.5 ? 1 : -1 },
  ];
  moon = { x: width * (0.74 + random() * 0.2), y: height * (0.08 + random() * 0.14), r: min * (0.045 + random() * 0.02) };

  stars = [
    [0.08, 0.17, 0.022], [0.165, 0.06, 0.015], [0.28, 0.055, 0.02],
    [0.435, 0.115, 0.017], [0.575, 0.08, 0.021], [0.69, 0.155, 0.016],
    [0.13, 0.4, 0.021], [0.315, 0.5, 0.026], [0.625, 0.335, 0.015],
    [0.75, 0.41, 0.017],
  ].map(([x, y, r]) => ({
    x: x * width, y: y * height, r: r * min,
    phase: random() * TAU, speed: 0.6 + random() * 1.2,
  }));

  const particleCount = Math.max(120, Math.round(1100 * density));
  particles = Array.from({ length: particleCount }, () => ({
    x: random() * width,
    y: random() * (horizon - 6),
    color: (random() * 8) | 0,
    len: rnd(5, 13),
    speed: rnd(22, 55),
    phase: random() * TAU,
  }));

  motes = Array.from({ length: Math.max(30, Math.round(90 * density)) }, () => ({
    x: random() * 2 - 1,
    y: random() * 2 - 1,
    z: random() * SCENE_DEPTH,
    r: 0.7 + random() * 1.6,
    alpha: 0.2 + random() * 0.5,
    phase: random() * TAU,
  }));

  buckets = Array.from({ length: FLOW_COLORS.length }, () => []);
}

function currentSceneLine(): number {
  if (props.preview || props.backgroundOnly) return 0;
  return displayLines.value[activeDisplayIndex.value]?.sceneId ?? 0;
}

function endSceneScroll(): void {
  scrolling = false;
  const wrap = sceneWrap.value;
  if (wrap) {
    wrap.style.transform = '';
    wrap.style.opacity = '';
  }
  const leave = leaving.value;
  if (leave) {
    leave.style.opacity = '0';
    leave.style.transform = '';
  }
}

/** 换行：把当前画面拍下来作为"掠过层"，重建下一幅画，镜头向前推进到新画面。 */
function beginSceneScroll(now: number, line: number): void {
  const wrap = sceneWrap.value;
  const leave = leaving.value;
  const ctx = leavingCtx;
  if (!wrap || !leave || !ctx || !paintCtx || !fx.value) {
    rebuildScene(line);
    return;
  }
  if (scrolling) endSceneScroll();
  // 快照之前先把当前这幅补完，避免拍到半幅画
  if (drawn < strokes.length) {
    paintBatch(drawn, strokes.length);
    drawn = strokes.length;
    vignette();
  }
  ctx.clearRect(0, 0, width, height);
  ctx.globalCompositeOperation = 'source-over';
  ctx.drawImage(paint.value as HTMLCanvasElement, 0, 0, width, height);
  ctx.globalCompositeOperation = 'screen';
  ctx.drawImage(fx.value, 0, 0, width, height);
  ctx.globalCompositeOperation = 'source-over';
  leave.style.opacity = '1';
  rebuildScene(line);
  wrap.style.opacity = '0';
  scrollStart = now;
  scrolling = true;
}

function sceneSeedFor(line: number): number {
  return ((Math.imul(line + 1, 2654435761) >>> 0) || 1);
}

/** 用行号当种子重建整幅画：换一行 = 另一幅画（换色系、旋涡、月亮、柏树那边）。 */
function rebuildScene(line: number): void {
  sceneLine = line;
  const seed = sceneSeedFor(line);
  seedRandom(seed);
  scenePalette = (seed >>> 5) % NIGHT_PALETTES.length;
  sceneCypressRight = ((seed >>> 11) & 1) === 1;
  layout();
  buildScene();
  random = Math.random;
  glowSprite = glowSpriteFor('255,226,150');

  const ctx = paintCtx;
  if (ctx) {
    const palette = NIGHT_PALETTES[scenePalette];
    ctx.clearRect(0, 0, width, height);
    const background = ctx.createLinearGradient(0, 0, 0, height);
    background.addColorStop(0, palette[1]);
    background.addColorStop(0.55, palette[3]);
    background.addColorStop(1, palette[0]);
    ctx.fillStyle = background;
    ctx.fillRect(0, 0, width, height);
  }
  drawn = 0;
  if (props.preview || motion?.matches) {
    paintBatch(0, strokes.length);
    drawn = strokes.length;
    vignette();
  }
}

function resize(): void {
  const paintElement = paint.value;
  const fxElement = fx.value;
  const lyricElement = lyricsLayer.value;
  if (!paintElement || !fxElement) return;
  const cssWidth = paintElement.clientWidth || paintElement.parentElement?.clientWidth || 0;
  const cssHeight = paintElement.clientHeight || paintElement.parentElement?.clientHeight || 0;
  if (!cssWidth || !cssHeight) return;

  viewWidth = cssWidth;
  viewHeight = cssHeight;

  // 窗口尺寸变化不再重新生成背景：整幅画已经在画布上，让 CSS 拉伸即可。
  // 只有第一次、或者宽高比变化太大（>35%）时才重画，避免一直拖窗口时每 140ms 全量重建笔触。
  const aspect = width > 0 ? (cssWidth / cssHeight) / (width / height) : 1;
  const rebuild = !ready || Math.abs(aspect - 1) > 0.35;
  if (rebuild) {
    width = cssWidth;
    height = cssHeight;
    ratio = props.preview ? Math.min(window.devicePixelRatio || 1, 1.5) : themePixelRatio(cssWidth, cssHeight, isMobile);
    density = props.preview ? 0.34 : isMobile ? 0.42 : 1;

    for (const element of [paintElement, fxElement, leaving.value].filter(Boolean) as HTMLCanvasElement[]) {
      const pixelWidth = Math.max(1, Math.round(width * ratio));
      const pixelHeight = Math.max(1, Math.round(height * ratio));
      if (element.width !== pixelWidth || element.height !== pixelHeight) {
        element.width = pixelWidth;
        element.height = pixelHeight;
      }
    }
    paintCtx = paintElement.getContext('2d');
    fxCtx = fxElement.getContext('2d');
    leavingCtx = leaving.value?.getContext('2d') ?? null;
    if (!paintCtx || !fxCtx) return;
    paintCtx.setTransform(ratio, 0, 0, ratio, 0, 0);
    fxCtx.setTransform(ratio, 0, 0, ratio, 0, 0);
    leavingCtx?.setTransform(ratio, 0, 0, ratio, 0, 0);

    spriteCache.clear();
    elapsed = 0;
    lastFrame = 0;
    ready = true;
    endSceneScroll();
    rebuildScene(currentSceneLine());
    if (!(motion?.matches || props.preview)) loop.sync();
  }

  // 歌词画布按视口尺寸重设（很便宜，内容每帧都会重画）。
  if (lyricElement) {
    const nextLyricRatio = props.preview
      ? Math.min(window.devicePixelRatio || 1, 1.5)
      : Math.min(window.devicePixelRatio || 1, 3);
    if (nextLyricRatio !== lyricRatio) {
      lyricRatio = nextLyricRatio;
      spriteCache.clear();   // 精灵是按 lyricRatio 画的
    }
    const lyricWidth = Math.max(1, Math.round(viewWidth * lyricRatio));
    const lyricHeight = Math.max(1, Math.round(viewHeight * lyricRatio));
    if (lyricElement.width !== lyricWidth || lyricElement.height !== lyricHeight) {
      lyricElement.width = lyricWidth;
      lyricElement.height = lyricHeight;
    }
    lyricCtx = lyricElement.getContext('2d');
    lyricCtx?.setTransform(lyricRatio, 0, 0, lyricRatio, 0, 0);
  }
}


/** 穿行式歌词相机：沿 Z 平滑飞向目标（同"穿行"主题的 target / camera）。 */
function updateLyricCamera(dt: number): void {
  const target = lyricTarget();
  if (!lyricCameraReady) {
    lyricCamera = target;
    lyricCameraReady = true;
  }
  const reduced = Boolean(motion?.matches);
  const distance = target - lyricCamera;
  if (reduced || Math.abs(distance) > LYRIC_SPACING * 3) lyricCamera = target;
  else if (Math.abs(distance) > 0.1) lyricCamera += distance * (1 - Math.exp(-dt / 0.185));
  // 相机 XY 跟着当前这句的世界坐标走：这句永远在屏幕正中，
  // 换句时相机就从一个象限滑到下一个象限（歌词在空间里不动，是相机在动）。
  const activeIndex = Math.max(0, activeDisplayIndex.value);
  const activePosition = lyricPositions.value[activeIndex] ?? { x: 0, y: 0 };
  const targetX = activePosition.x * viewWidth * 0.43;
  const targetY = activePosition.y * viewHeight * 0.52;
  if (!lyricCameraReady) {
    lyricOffsetX = targetX;
    lyricOffsetY = targetY;
  } else {
    const follow = reduced ? 1 : 1 - Math.exp(-dt / 0.42);
    lyricOffsetX += (targetX - lyricOffsetX) * follow;
    lyricOffsetY += (targetY - lyricOffsetY) * follow;
  }
}

/** 镜头这一句该飞到的位置：本句 + 进度 * 0.58 个行距（同"穿行"）。 */
function lyricTarget(): number {
  const index = Math.max(0, activeDisplayIndex.value);
  const currentLine = displayLines.value[index];
  const nextLine = displayLines.value[index + 1];
  const duration = nextLine && currentLine ? nextLine.time - currentLine.time : 0;
  const progress = currentLine && duration > 0
    ? clamp(((props.time ?? currentLine.time) - currentLine.time) / duration, 0, 1)
    : 0;
  return (index + progress * 0.4) * LYRIC_SPACING;
}

function frame(now: number): void {
  if (!ready) return;
  const dt = lastFrame ? Math.min(0.05, (now - lastFrame) / 1000) : 0.016;
  lastFrame = now;
  elapsed += dt;

  const targetLine = currentSceneLine();
  if (targetLine !== sceneLine) {
    if (motion?.matches) rebuildScene(targetLine);
    else beginSceneScroll(now, targetLine);
  }
  if (scrolling) {
    const progress = Math.min(1, (now - scrollStart) / SCENE_DOLLY_MS);
    const wrap = sceneWrap.value;
    const leave = leaving.value;
    // 背景只做交叉淡入淡出：镜头是往前飞的，不该看起来像平面在缩放。
    if (wrap) wrap.style.opacity = String(Math.min(1, progress * 1.4));
    if (leave) leave.style.opacity = String(1 - progress);
    if (progress >= 1) endSceneScroll();
  }

  updateLyricCamera(dt);

  if (drawn < strokes.length) {
        paintBatch(drawn, drawn + (props.backgroundOnly ? 8000 : 2600));
    if (drawn >= strokes.length) vignette();
  }
  flowStep(dt, elapsed);
}

const loop = useThemeLoop(frame, {
  isBackground: () => Boolean(props.backgroundOnly),
  backgroundFps: 24,
  idle: () => Boolean(motion?.matches) || Boolean(props.preview),
});


// 开头那些"作词/作曲/编曲…"的声明每条只显示 1-2 秒；如果每条都换背景，就是一两秒重建一次
// 整幅画，帧率会崩。把它们合并成一句"…"，整个声明段只算一个段落、一个背景。
// 只认署名标签：男：/女：/有时候：这种（对话/歌词里的冒号）不算
const CREDIT_LABELS = '作词|作曲|编曲|填词|谱曲|词曲|词|曲|演唱|原唱|制作人|制作|监制|混音师|混音|母带师|母带|和声|出品人|出品|发行|版权|录音师|录音|人声|配唱|策划|统筹|企划|宣传|封面|设计|摄影|导演|吉他|贝斯|鼓|键盘|钢琴|弦乐|编程|OP|SP';
const CREDIT_LINE = new RegExp(
  '^\\s*(?:' + CREDIT_LABELS + '|' + '(?:Lyricist|Lyrics?|Composer|Composed|Arranger|Arranged|Producer|Produced|Mixed|Mastered|Written|Performed|Vocals?|Backing|Music)(?:\\s+by)?' + ')\\s*[:：]',
  'i',
);
interface DisplayLine { time: number; text: string; end: number; from: number; to: number; sceneId: number; }
const lines = computed(() => props.lines ?? []);
const displayLines = computed<DisplayLine[]>(() => {
  const source = lines.value;
  const out: DisplayLine[] = [];
  const endOf = (index: number): number => {
    const line = source[index];
    return source[index + 1]?.time ?? props.trackDuration ?? line.time + 4;
  };
  for (let i = 0; i < source.length; ) {
    const line = source[i];
    if (CREDIT_LINE.test(line.text)) {
      let last = i;
      while (last + 1 < source.length) {
        const candidate = source[last + 1];
        if (CREDIT_LINE.test(candidate.text)) last += 1;
        else break;
      }
      out.push({ time: line.time, text: '…', end: endOf(last), from: i, to: last, sceneId: 0 });
      i = last + 1;
    } else {
      out.push({ time: line.time, text: line.text, end: endOf(i), from: i, to: i, sceneId: 0 });
      i += 1;
    }
  }
  // 只有这一句够长（>=3 秒）才换背景；一两秒的短句沿用上一个背景。
  let sceneId = 0;
  out.forEach((line, index) => {
    if (index > 0 && line.end - line.time >= 3) sceneId += 1;
    line.sceneId = sceneId;
  });
  return out;
});
/** props.active 指向原始行；换到合并后的显示行。 */
const activeDisplayIndex = computed(() => {
  const index = props.active ?? -1;
  if (index < 0) return -1;
  let found = -1;
  displayLines.value.forEach((line, displayIndex) => {
    if (index >= line.from && index <= line.to) found = displayIndex;
  });
  return found;
});
const current = computed(() => displayLines.value[activeDisplayIndex.value]);
const previous = computed(() => displayLines.value[activeDisplayIndex.value - 1]);
const next = computed(() => displayLines.value[activeDisplayIndex.value + 1]);
const glyphs = computed(() => Array.from(current.value?.text ?? ''));
const lit = computed(() => {
  const line = current.value;
  if (!line) return 0;
  const end = next.value?.time ?? line.end;
  const span = end > line.time ? end - line.time : 4;
  const progress = clamp(((props.time ?? line.time) - line.time) / span, 0, 1);
  return progress * glyphs.value.length;
});

// ---------- 歌词：画在独立画布上，和背景同一套笔触 ----------
// 参考 Apple Music 歌词的层次：当前句清晰、靠前的字亮起，上一/下一句缩小、变淡并带一点
// 景深模糊；换句时当前句上浮淡入。字本身用主题的笔触铺出来，再叠一层很淡的实心字身，
// 保证既像"画出来的"又读得清。
const LYRIC_FONT = '"Noto Sans SC", "Microsoft YaHei", "PingFang SC", sans-serif';
const LYRIC_WEIGHT = 500;
const LYRIC_TRACKING = 0.075;

interface LyricSprite {
  canvas: HTMLCanvasElement;
  width: number;
  height: number;
  pad: number;
  glyphWidths: number[];
  glyphOffsets: number[];
}

const spriteCache = new Map<string, { unlit: LyricSprite | null; lit: LyricSprite | null }>();
let measureCtx: CanvasRenderingContext2D | null = null;
let lyricCamera = 0;
let lyricCameraReady = false;
let lyricOffsetX = 0;
let lyricOffsetY = 0;

/** 每句在空间里的随机位置：和"穿行"一样用文本哈希算，相邻太近就错开。 */
const lyricPositions = computed(() => {
  const positions: { x: number; y: number }[] = [];
  displayLines.value.forEach((line, index) => {
    let hash = 2166136261 ^ index;
    for (let offset = 0; offset < line.text.length; offset++) {
      hash = Math.imul(hash ^ line.text.charCodeAt(offset), 16777619);
    }
    let x = ((hash >>> 0) % 997) / 996 - 0.5;
    let y = ((Math.imul(hash ^ (hash >>> 16), 2246822519) >>> 0) % 991) / 990 - 0.5;
    const previous = positions[index - 1];
    if (previous && Math.hypot(x - previous.x, y - previous.y) < 0.24) {
      x += x < 0 ? 0.5 : -0.5;
      y += y < 0 ? 0.3 : -0.3;
    }
    positions.push({ x, y });
  });
  return positions;
});

function lyricFont(size: number): string {
  return `${LYRIC_WEIGHT} ${size}px ${LYRIC_FONT}`;
}

function glyphLayout(text: string, size: number): { widths: number[]; offsets: number[]; total: number } {
  if (!measureCtx) measureCtx = document.createElement('canvas').getContext('2d');
  if (!measureCtx) return { widths: [], offsets: [], total: 0 };
  measureCtx.font = lyricFont(size);
  const tracking = size * LYRIC_TRACKING;
  const widths: number[] = [];
  const offsets: number[] = [];
  let x = 0;
  for (const glyph of Array.from(text)) {
    offsets.push(x);
    const w = measureCtx.measureText(glyph).width;
    widths.push(w);
    x += w + tracking;
  }
  return { widths, offsets, total: widths.length ? x - tracking : 0 };
}

/** 把一行字画成"背景同款笔触"：按高度取色铺短弧笔触，再用字形做遮罩。 */
function buildLyricSprite(text: string, size: number, warm: boolean): LyricSprite | null {
  const glyphs = Array.from(text);
  const { widths, offsets, total } = glyphLayout(text, size);
  if (!total) return null;
  const pad = Math.ceil(size * 0.34);
  const cssWidth = Math.ceil(total) + pad * 2;
  const cssHeight = Math.ceil(size * 1.32) + pad * 2;
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(cssWidth * lyricRatio));
  canvas.height = Math.max(1, Math.round(cssHeight * lyricRatio));
  const ctx = canvas.getContext('2d');
  if (!ctx) return null;
  ctx.setTransform(lyricRatio, 0, 0, lyricRatio, 0, 0);
  // 上亮下深：同一块字里也有光从上往下落的层次
  const palette = warm
    ? ['#fff8e2', '#ffeec2', '#ffdf9b', '#f4c96f', '#dda650']
    : ['#ffffff', '#f1f7fc', '#dfecf6', '#c2dcec', '#9fc4de'];
  const strokeCount = Math.max(36, Math.round((cssWidth * cssHeight) / (warm ? 30 : 44)));
  ctx.lineCap = 'round';
  for (let i = 0; i < strokeCount; i += 1) {
    const x = rnd(0, cssWidth);
    const y = rnd(0, cssHeight);
    const len = rnd(size * 0.18, size * 0.42);
    const angle = rnd(-0.5, 0.5);
    const depth = Math.min(palette.length - 1, Math.max(0, Math.floor((y / cssHeight) * palette.length)));
    ctx.strokeStyle = palette[depth];
    ctx.globalAlpha = warm ? rnd(0.62, 1) : rnd(0.5, 0.9);
    ctx.lineWidth = rnd(size * 0.032, size * 0.082);
    ctx.beginPath();
    ctx.moveTo(x - Math.cos(angle) * len * 0.5, y - Math.sin(angle) * len * 0.5);
    ctx.quadraticCurveTo(x + rnd(-2.5, 2.5), y + rnd(-2.5, 2.5), x + Math.cos(angle) * len * 0.5, y + Math.sin(angle) * len * 0.5);
    ctx.stroke();
  }
  const font = lyricFont(size);
  const centreY = cssHeight / 2;
  // 字形先画到一张临时画布上，再一次性 destination-in：多次 fillText 连用 destination-in
  // 会逐次求交集，后面的字会把前面的擦掉。
  const mask = document.createElement('canvas');
  mask.width = canvas.width;
  mask.height = canvas.height;
  const maskCtx = mask.getContext('2d');
  if (!maskCtx) return null;
  maskCtx.setTransform(lyricRatio, 0, 0, lyricRatio, 0, 0);
  maskCtx.font = font;
  maskCtx.textBaseline = 'middle';
  maskCtx.textAlign = 'left';
  maskCtx.fillStyle = '#fff';
  for (let i = 0; i < widths.length; i += 1) maskCtx.fillText(glyphs[i], pad + offsets[i], centreY);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'destination-in';
  ctx.drawImage(mask, 0, 0, cssWidth, cssHeight);
  // 实心字身：笔触之间不留断笔。小屏/手机上笔画更细、背景更花，字身要更实才看得清。
  // 注意：ctx 之前只给 maskCtx 设过 font/baseline/align，这里必须重新设，
  // 否则 fillText 会用默认 10px、alphabetic 基线画到错的位置，字身等于没画。
  ctx.globalCompositeOperation = 'source-over';
  ctx.font = font;
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'left';
  const dense = isMobile || viewWidth < 720;
  ctx.fillStyle = warm
    ? `rgba(255, 240, 205, ${dense ? 0.86 : 0.62})`
    : `rgba(234, 244, 255, ${dense ? 0.82 : 0.55})`;
  for (let i = 0; i < widths.length; i += 1) ctx.fillText(glyphs[i], pad + offsets[i], centreY);
  return { canvas, width: cssWidth, height: cssHeight, pad, glyphWidths: widths, glyphOffsets: offsets };
}

function lyricSprites(text: string, size: number): { unlit: LyricSprite | null; lit: LyricSprite | null } {
  const key = `${size}|${text}`;
  const cached = spriteCache.get(key);
  if (cached) return cached;
  const entry = { unlit: buildLyricSprite(text, size, false), lit: buildLyricSprite(text, size, true) };
  spriteCache.set(key, entry);
  if (spriteCache.size > 10) spriteCache.delete(spriteCache.keys().next().value as string);
  return entry;
}

function lyricFontSize(): number {
  return Math.max(22, Math.min(64, Math.min(viewWidth, viewHeight) * 0.088));
}

/** 画一句歌词：按它在 3D 里的 z 投影，离镜头越近越大；只有当前句逐字亮起。 */
function drawLyricLine(
  ctx: CanvasRenderingContext2D,
  item: { index: number; z: number; x: number; y: number; scale: number; opacity: number },
  active: number,
  baseSize: number,
): void {
  const line = displayLines.value[item.index];
  if (!line?.text) return;
  // 一行太长就只缩这一行，别撑出屏幕
  const room = Math.max(80, viewWidth * 0.82);
  let size = baseSize;
  const { total } = glyphLayout(line.text, size);
  if (total > room) size = Math.max(14, Math.floor(size * room / total));
  const sprites = lyricSprites(line.text, size);
  const unlit = sprites.unlit;
  if (!unlit) return;

  const sx = viewWidth / 2 + item.x * item.scale;
  const sy = viewHeight / 2 + item.y * item.scale;
  const w = unlit.width * item.scale;
  const h = unlit.height * item.scale;
  const isActive = item.index === active;
  const drawSprite = (sprite: LyricSprite, glow?: string, alpha = 1): void => {
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, item.opacity * alpha));
    if (glow) {
      ctx.shadowColor = glow;
      ctx.shadowBlur = size * item.scale * 0.36;
    } else {
      ctx.shadowColor = 'rgba(2, 6, 18, 0.9)';
      ctx.shadowBlur = size * item.scale * 0.3;
    }
    ctx.drawImage(sprite.canvas, sx - w / 2, sy - h / 2, w, h);
    ctx.restore();
  };

  drawSprite(unlit, undefined, isActive ? 0.95 : 0.8);
  if (!isActive || !sprites.lit) return;
  const glyphCount = unlit.glyphWidths.length;
  const litCount = Math.max(0, Math.min(glyphCount, lit.value));
  if (litCount <= 0) return;
  const litSprite = sprites.lit;
  const glow = props.glowColor || '';
  // 一个字一个字地从亮色字里裁出来画，不再用 clip：
  // shadowBlur 被 clip 一裁，光晕会在裁切边被切平，看着就是字外套着一个矩形。
  const fullStop = Math.min(glyphCount, Math.floor(litCount));
  for (let i = 0; i <= fullStop && i < glyphCount; i += 1) {
    const portion = i < fullStop ? 1 : litCount - fullStop;
    if (portion <= 0) break;
    const x0 = unlit.pad + unlit.glyphOffsets[i];
    const gw = unlit.glyphWidths[i] * portion;
    ctx.save();
    ctx.globalAlpha = Math.max(0, Math.min(1, item.opacity));
    if (glow) {
      ctx.shadowColor = glow;
      // 逐字发光用较小的光晕，整句发光用更大的扩散。
      ctx.shadowBlur = size * item.scale * (props.glowPerCharacter ? 0.28 : 0.5);
    }
    ctx.drawImage(
      litSprite.canvas,
      x0 * lyricRatio, 0, gw * lyricRatio, unlit.height * lyricRatio,
      sx - w / 2 + x0 * item.scale, sy - h / 2, gw * item.scale, h,
    );
    ctx.restore();
  }
}

function drawLyrics(): void {
  const ctx = lyricCtx;
  if (!ctx) return;
  ctx.clearRect(0, 0, viewWidth, viewHeight);
  if (props.preview || props.backgroundOnly) return;
  if (!lines.value.length) return;
  const active = activeDisplayIndex.value;
  const camera = lyricCameraReady ? lyricCamera : lyricTarget();
  const first = Math.max(0, Math.floor(camera / LYRIC_SPACING) - 1);
  const visible: { index: number; z: number; x: number; y: number; scale: number; opacity: number }[] = [];
  for (let index = first; index < Math.min(displayLines.value.length, first + 8); index += 1) {
    const z = camera - index * LYRIC_SPACING;
    if (z > 540) continue;                       // 已经飞过镜头
    const opacity = index === active
      ? 1                                        // 当前句永远清晰，且始终居中
      : z > 200
        ? Math.max(0, 1 - (z - 200) / 340)         // 贴近镜头时迅速淡出
        : Math.max(0.08, 1 + Math.min(0, z) / 2300); // 远处淡入
    if (opacity <= 0.01) continue;
    const position = lyricPositions.value[index] ?? { x: 0, y: 0 };
    const x = position.x * viewWidth * 0.43 - lyricOffsetX;
    const y = position.y * viewHeight * 0.52 - lyricOffsetY;
    visible.push({ index, z, x, y, scale: LYRIC_PERSPECTIVE / (LYRIC_PERSPECTIVE - z), opacity });
  }
  // 远的先画、近的后画，才会有前后遮挡关系
  visible.sort((a, b) => a.z - b.z);
  const baseSize = lyricFontSize();
  for (const item of visible) drawLyricLine(ctx, item, active, baseSize);
}


onMounted(() => {
  resize();
      resizeObserver = new ResizeObserver(() => {
    window.clearTimeout(resizeTimer);
    resizeTimer = window.setTimeout(() => resize(), 140);
  });
  if (paint.value) resizeObserver.observe(paint.value);
});

onBeforeUnmount(() => {
  window.clearTimeout(resizeTimer);
  resizeObserver?.disconnect();
  loop.stop();
});
</script>

<template>
  <div class="star-vortex theme-background-surface"
    :class="{ 'is-preview': preview, 'background-only': backgroundOnly && !preview }">
    <div ref="sceneWrap" class="vortex-scene">
      <canvas ref="paint" class="vortex-layer theme-native-background" aria-hidden="true" />
      <canvas ref="fx" class="vortex-layer vortex-flow theme-native-background" aria-hidden="true" />
    </div>
    <canvas ref="leaving" class="vortex-layer vortex-leaving" aria-hidden="true" />
    <div class="vortex-lyrics-stage">
      <canvas ref="lyricsLayer" class="vortex-layer vortex-lyrics-layer" aria-hidden="true" />
    </div>

    <div v-if="!preview && !backgroundOnly" class="vortex-lyrics">
      <p v-if="title || artist" class="vortex-meta">
        <span v-if="title">{{ title }}</span>
        <span v-if="title && artist" class="vortex-dot">·</span>
        <span v-if="artist">{{ artist }}</span>
      </p>
      <div class="vortex-window">
        <p class="vortex-neighbor">{{ previous?.text }}</p>
        <Transition name="vortex-line">
          <p v-if="current" :key="`${activeDisplayIndex}:${current.time}`" class="vortex-current">
            <span class="sr-only">{{ current.text }}</span>
            <span aria-hidden="true"><span v-for="(glyph, index) in glyphs" :key="index" class="vortex-glyph"
              :class="{ lit: lit > index }">{{ glyph }}</span></span>
          </p>
        </Transition>
        <p class="vortex-neighbor">{{ next?.text }}</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.star-vortex {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: #070d1e;
  color: #e8eefc;
}

/* 歌词自己的 3D 舞台：和背景不在同一个 preserve-3d 上下文里，
   否则 Z 为负时（还在远处）会被背景挡住——按深度排序，不是按 DOM 顺序。 */
.vortex-lyrics-stage {
  position: absolute;
  inset: 0;
  perspective: 1100px;
  perspective-origin: 50% 50%;
  pointer-events: none;
  z-index: 2;
}

.vortex-scene {
  position: absolute;
  inset: 0;
  transform-origin: center;
  will-change: transform, opacity;
}

/* 上一幅画的快照：换行时淡出。 */
.vortex-leaving {
  pointer-events: none;
  opacity: 0;
}

.vortex-layer {
  position: absolute;
  inset: 0;
  display: block;
  /* canvas 是替换元素：只写 inset 会退回成 300×150 的默认尺寸。 */
  width: 100%;
  height: 100%;
}


.vortex-flow {
  mix-blend-mode: screen;
  pointer-events: none;
}

/* 歌词单独一层，普通混合：screen 会把它和亮背景加在一起，越描越看不清。
   Z 由 applyCamera 每帧写：从远处飞近镜头。 */
.vortex-lyrics-layer {
  pointer-events: none;
  will-change: transform;
}

.vortex-lyrics {
  position: absolute;
  inset: 0;
  display: grid;
  place-content: center;
  justify-items: center;
  gap: clamp(6px, 1.4vh, 14px);
  padding: clamp(18px, 4vh, 40px) clamp(18px, 6vw, 96px);
  text-align: center;
  /* 看得见的歌词已经画在 fx 画布上（和背景同一套笔触、水平垂直居中）。
     这里只留透明的点击热区与读屏文字；标题行单独浮在顶部。 */
  pointer-events: none;
}

.vortex-meta {
  position: absolute;
  top: clamp(16px, 4.5vh, 40px);
  left: 0;
  right: 0;
  padding-inline: 12px;
  margin: 0;
  font-size: clamp(10px, 1.05vw, 13px);
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: rgb(206 224 250 / 62%);
}

.vortex-dot {
  margin-inline: 0.5em;
  opacity: 0.6;
}

.vortex-window {
  opacity: 0;
  pointer-events: auto;
  display: grid;
  gap: clamp(6px, 1.3vh, 16px);
  max-width: min(92vw, 56em);
}

.vortex-current {
  margin: 0;
  font-size: clamp(20px, 4.4vw, 60px);
  font-weight: 700;
  line-height: 1.28;
  letter-spacing: 0.01em;
  white-space: pre-line;
  color: rgb(214 230 250 / 52%);
  text-shadow: 0 2px 18px rgb(3 8 22 / 72%);
  cursor: pointer;
}

.vortex-glyph {
  transition: color 260ms ease-out, text-shadow 260ms ease-out;
}


.vortex-glyph.lit {
  color: #ffe9a4;
  text-shadow:
    0 0 0.14em rgb(255 224 140 / 85%),
    0 0 0.46em rgb(255 205 110 / 55%),
    0 0 1.1em rgb(255 190 80 / 28%);
}

.vortex-neighbor {
  margin: 0;
  min-block-size: 1.6lh;
  font-size: clamp(11px, 1.5vw, 20px);
  line-height: 1.4;
  color: rgb(196 214 240 / 42%);
  cursor: pointer;
  transition: color 200ms ease;
}

.vortex-neighbor:hover {
  color: rgb(222 236 255 / 68%);
}

.vortex-line-enter-active,
.vortex-line-leave-active {
  transition: opacity 320ms ease, transform 320ms ease;
}

.vortex-line-enter-from {
  opacity: 0;
  transform: translateY(10px);
}

.vortex-line-leave-to {
  opacity: 0;
  transform: translateY(-8px);
}


.star-vortex.is-preview {
  position: relative;
  width: 100%;
  /* 不要写 height:100%：优先级比抽屉的 .theme-preview 高，而父级没定高，
     预览会塌成 0 高。高度交给抽屉的 .theme-preview（100px / 窄屏 65px / 横排 45px）。 */
  border-radius: 9px;
}

@media (prefers-reduced-motion: reduce) {
  .vortex-glyph,
  .vortex-line-enter-active,
  .vortex-line-leave-active,
  .vortex-neighbor {
    transition: none;
  }
}
</style>
