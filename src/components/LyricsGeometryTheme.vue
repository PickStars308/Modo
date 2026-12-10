<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

interface Line { text: string; time: number }
const props = defineProps<{
  backgroundOnly?: boolean;
  lines: Line[];
  active: number;
  time?: number;
  glowColor?: string;
  glowPerCharacter?: boolean;
  customBackground?: boolean;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();

const canvas = ref<HTMLCanvasElement | null>(null);
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const activeLine = computed(() => props.lines[props.active]);
const emit = defineEmits<{ seek: [time: number] }>();
let lyricHit: { left: number; right: number; top: number; bottom: number; time: number } | undefined;
let hitTime: number | undefined;

function seekCanvasLyric(event: MouseEvent): void {
  const hit = lyricHit;
  const rect = canvas.value?.getBoundingClientRect();
  if (props.backgroundOnly || !hit || !rect) return;
  const x = event.clientX - rect.left;
  const y = event.clientY - rect.top;
  if (x >= hit.left && x <= hit.right && y >= hit.top && y <= hit.bottom) emit('seek', hit.time);
}
let lastFrame = 0;
let elapsed = 0;
let staticRendered = false;
watch(() => [props.glowColor, props.glowPerCharacter, props.customBackground], () => { staticRendered = false; });
let levels = new Uint8Array(0);
const dotTiles = new Map<string, HTMLCanvasElement>();
const fieldLight = [[242, 244, 247], [223, 226, 231]];
const fieldDark = [[25, 26, 32], [15, 16, 20]];
let tone = 0;
let toneFrom = 0;
let toneTarget = 0;
let toneProgress = 1;
let panelStart = 0;
let panelLine = -1;
let sceneClock = 0;
let sceneDelta = 16;
let renderSeed = 0;
let drawnPart: { text: string; kind: number; time: number; seed: number } | undefined;
let composeFor = '';
let firstPanel = 0;
let secondPanel = 1;
let lastPanel = -1;
let retired: { text: string; kind: number; time: number; seed: number; at: number } | undefined;

const panelSpan = 4;
const retireFade = .4;
const barRows = [.17, .45, .71];
const towers = [0, 1, 2, 3, 4];
const bubbles = [0, 1, 2, 3, 4, 5, 6];
const sizeSteps = [1, .84, .72, .92];
const fonts = '"Microsoft YaHei", "PingFang SC", system-ui, sans-serif';

function noise(seed: number): number {
  const value = Math.sin(seed * 91.7 + 41.3) * 43758.5453;
  return value - Math.floor(value);
}

function inkColor(): string {
  return toneColor([22, 22, 27], [233, 233, 238], tone);
}

function toneColor(light: number[], dark: number[], amount: number): string {
  const mixed = light.map((value, index) => Math.round(value + (dark[index] - value) * amount));
  return `rgb(${mixed[0]},${mixed[1]},${mixed[2]})`;
}

function dotTileFor(color: string): HTMLCanvasElement {
  const cached = dotTiles.get(color);
  if (cached) return cached;
  const tile = document.createElement('canvas');
  tile.width = 14;
  tile.height = 14;
  const tileCtx = tile.getContext('2d');
  if (tileCtx) {
    tileCtx.fillStyle = color;
    tileCtx.beginPath();
    tileCtx.arc(7, 7, 1.7, 0, Math.PI * 2);
    tileCtx.fill();
  }
  dotTiles.set(color, tile);
  return tile;
}

function ease(value: number): number {
  const clamped = Math.max(0, Math.min(1, value));
  return 1 - (1 - clamped) ** 3;
}

function isCredit(text: string): boolean {
  return /[:：]/u.test(text);
}

let sectionKey = -1;
let sectionValue = 0;

function sectionIndex(active: number): number {
  if (sectionKey === active) return sectionValue;
  let sung = 0;
  for (let index = 0; index < active; index += 1) {
    const text = props.lines[index]?.text.trim() ?? '';
    if (text && !isCredit(text)) sung += 1;
  }
  sectionKey = active;
  sectionValue = Math.floor(sung / 3);
  return sectionValue;
}

function sectionIsDark(active: number): boolean {
  return sectionIndex(active) % 2 === 0;
}

tone = sectionIsDark(0) ? 1 : 0;
toneFrom = tone;
toneTarget = tone;

function audioLevel(): number {
  const analyser = props.analyser;
  if (!analyser) return 0;
  if (levels.length !== analyser.frequencyBinCount) levels = new Uint8Array(analyser.frequencyBinCount);
  analyser.getByteFrequencyData(levels);
  let sum = 0;
  let count = 0;
  for (let index = 0; index < levels.length; index += 6) {
    sum += levels[index];
    count += 1;
  }
  return count ? Math.min(1, sum / count / 190) : 0;
}

/// 点阵 pattern 缓存：颜色是常量，只有 DOMMatrix 每帧变，
/// 之前每帧重建 pattern 会平白增加分配与光栅化开销。
const dotPatterns = new Map<string, CanvasPattern | null>();
let patternsInvalid = true;

function patternFor(ctx: CanvasRenderingContext2D, color: string): CanvasPattern | null {
  if (patternsInvalid) {
    dotPatterns.clear();
    patternsInvalid = false;
  }
  if (dotPatterns.has(color)) return dotPatterns.get(color) ?? null;
  const pattern = ctx.createPattern(dotTileFor(color), 'repeat');
  dotPatterns.set(color, pattern);
  return pattern;
}

function drawScreen(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, level: number, amount: number): void {
  const strength = .21 + level * .12 + Math.sin(time * .5) * .03;
  const matrix = new DOMMatrix().translate((time * 6) % 14, (time * 4.4) % 14).rotate(Math.sin(time / 23) * 9);
  const layers: [string, number][] = [['#1b1d22', 1 - amount], ['#8d949f', amount]];
  layers.forEach(([color, weight]) => {
    if (weight <= .01) return;
    const pattern = patternFor(ctx, color);
    if (!pattern) return;
    pattern.setTransform(matrix);
    ctx.save();
    ctx.globalAlpha = strength * weight;
    ctx.fillStyle = pattern;
    ctx.fillRect(0, 0, width, height);
    ctx.restore();
  });
}

function breakLine(text: string, base: number, limit: number): string[] {
  const glyphs = Array.from(text);
  if (glyphs.length <= 16 || glyphs.length * base <= limit) return [text];
  let cut = Math.ceil(glyphs.length / 2);
  for (let offset = 0; offset < 4; offset++) {
    const candidate = Math.ceil(glyphs.length / 2) + offset;
    if (/[，。、！？；：,.!?;:]/u.test(glyphs[candidate - 1] ?? '')) {
      cut = candidate;
      break;
    }
  }
  return [glyphs.slice(0, cut).join(''), glyphs.slice(cut).join('')];
}

function drawWord(ctx: CanvasRenderingContext2D, width: number, height: number, text: string, middle: number, seed: number, time: number, alpha: number, compact = false, limit = width * .88): void {
  const glyphs = Array.from(text);
  if (!glyphs.length) return;
  const base = Math.max(22, Math.min(width * .085, height * .17)) * (compact ? .5 : 1);
  const sizes = glyphs.map((_, index) => base * sizeSteps[(index + seed) % sizeSteps.length]);
  ctx.save();
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  const advances: number[] = [];
  let lineWidth = 0;
  glyphs.forEach((glyph, index) => {
    ctx.font = `700 ${sizes[index]}px ${fonts}`;
    const advance = ctx.measureText(glyph).width;
    advances.push(advance);
    lineWidth += advance;
  });
  const fit = Math.min(1, limit / Math.max(1, lineWidth));
  let x = (width - lineWidth * fit) * .5;
  ctx.globalCompositeOperation = props.customBackground ? 'source-over' : 'difference';
  ctx.fillStyle = '#ffffff';
  glyphs.forEach((glyph, index) => {
    const shown = ease((time - (compact ? .6 : 1.05) - index * .06) / .7);
    if (shown > .004) {
      ctx.font = `700 ${sizes[index] * fit}px ${fonts}`;
      ctx.globalAlpha = alpha * shown;
      const y = middle + (1 - shown) * 14;
      if (hitTime !== undefined) {
        const halfHeight = sizes[index] * fit * .55;
        const right = x + advances[index] * fit;
        if (!lyricHit) lyricHit = { left: x, right, top: y - halfHeight, bottom: y + halfHeight, time: hitTime };
        else {
          lyricHit.right = Math.max(lyricHit.right, right);
          lyricHit.top = Math.min(lyricHit.top, y - halfHeight);
          lyricHit.bottom = Math.max(lyricHit.bottom, y + halfHeight);
        }
      }
      ctx.shadowBlur = 0;
      if (props.customBackground) {
        ctx.strokeStyle = '#05060ac4';
        ctx.lineWidth = 2;
        ctx.strokeText(glyph, x, y);
      }
      if (props.glowColor) {
        const start = (compact ? .6 : 1.05) + (props.glowPerCharacter ? index : glyphs.length - 1) * .06;
        ctx.shadowColor = props.glowColor;
        ctx.shadowBlur = 18 * ease((time - start) / .35);
      }
      ctx.fillText(glyph, x, y);
    }
    x += advances[index] * fit;
  });
  ctx.restore();
}

interface Block {
  x: number;
  y: number;
  w: number;
  h: number;
  from: [number, number];
}

function withAlpha(color: string, alpha: number): string {
  const match = color.match(/^rgba?\((\d+),\s*(\d+),\s*(\d+)/);
  if (!match) return color;
  return `rgba(${match[1]}, ${match[2]}, ${match[3]}, ${alpha})`;
}

interface RayLine {
  angle: number;
  cx: number;
  cy: number;
  thickness: number;
}

const rayLines: RayLine[] = [];

function rayTarget(index: number): RayLine {
  const seed = renderSeed * 29 + index * 61;
  return {
    angle: noise(seed) * Math.PI,
    cx: noise(seed + 1) * 1.4 - .2,
    cy: noise(seed + 2) * 1.4 - .2,
    thickness: (0.8 + noise(seed + 3) * 3.4) * 5,
  };
}

function stepRayLines(): void {
  const targets = [0, 1, 2].map(rayTarget);
  if (rayLines.length !== targets.length) {
    rayLines.length = 0;
    targets.forEach((target) => rayLines.push({ ...target }));
    return;
  }
  const rate = Math.min(.9, sceneDelta / 420);
  targets.forEach((target, index) => {
    const line = rayLines[index];
    let delta = target.angle - line.angle;
    if (delta > Math.PI / 2) delta -= Math.PI;
    if (delta < -Math.PI / 2) delta += Math.PI;
    line.angle = (line.angle + delta * rate + Math.PI) % Math.PI;
    line.cx += (target.cx - line.cx) * rate;
    line.cy += (target.cy - line.cy) * rate;
    line.thickness += (target.thickness - line.thickness) * rate;
  });
}

function drawRays(ctx: CanvasRenderingContext2D, width: number, height: number, ink: string, alpha: number): void {
  stepRayLines();
  ctx.save();
  ctx.lineCap = 'butt';
  const diag = Math.hypot(width, height);
  const reach = diag * 1.6;
  for (let i = 0; i < rayLines.length; i += 1) {
    const line = rayLines[i];
    const dx = Math.cos(line.angle);
    const dy = Math.sin(line.angle);
    const cx = width * line.cx;
    const cy = height * line.cy;
    ctx.strokeStyle = withAlpha(ink, alpha);
    ctx.lineWidth = line.thickness;
    ctx.beginPath();
    ctx.moveTo(cx - dx * reach, cy - dy * reach);
    ctx.lineTo(cx + dx * reach, cy + dy * reach);
    ctx.stroke();
  }
  ctx.restore();
}

function drawCrosses(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.strokeStyle = ink;
  ctx.lineCap = 'round';
  const columns = [.1, .5, .9];
  columns.forEach((column, col) => {
    const count = 3 + Math.floor(noise(renderSeed * 7 + col * 13) * 3);
    for (let i = 0; i < count; i += 1) {
      const shown = ease((time - 1.2 - i * .07 - col * .05) / .5);
      if (shown <= .004) continue;
      const size = (14 + noise(renderSeed * 43 + i * 19 + col * 31) * 16) * (height / 900);
      const centerY = (.12 + i * (.76 / Math.max(1, count - 1))) * height + (1 - shown) * 10;
      const centerX = (column + (noise(renderSeed * 23 + i * 11 + col * 7) - .5) * .06) * width;
      const angle = noise(renderSeed * 41 + i * 17 + col * 5) * Math.PI;
      ctx.save();
      ctx.globalAlpha = alpha * shown * (.5 + .5 * Math.abs(Math.sin(time * .6 + i)));
      ctx.translate(centerX, centerY);
      ctx.rotate(angle);
      ctx.lineWidth = Math.max(2, height * .0038);
      ctx.beginPath();
      ctx.moveTo(-size, -size);
      ctx.lineTo(size, size);
      ctx.moveTo(size, -size);
      ctx.lineTo(-size, size);
      ctx.stroke();
      ctx.restore();
    }
  });
  ctx.restore();
}

interface Band {
  top: number;
  bottom: number;
}

function wordBand(middle: number, width: number, height: number): Band {
  const base = Math.max(22, Math.min(width * .085, height * .17));
  return { top: middle - base * .72, bottom: middle + base * .72 };
}

function hatchBlock(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, level: number, seed: number, keepClear?: Band): void {
  const insetX = w * (.1 + noise(seed + 3) * .1);
  const insetY = h * (.1 + noise(seed + 7) * .1);
  const regionW = w - insetX * 2;
  const regionH = h - insetY * 2;
  if (regionW < 8 || regionH < 8) return;
  const pitch = Math.max(4, Math.min(regionW, regionH) / (3 + Math.floor(noise(seed + 11) * 3)));
  const left = x + insetX;
  const top = y + insetY;
  ctx.save();
  ctx.globalAlpha = level * .95;
  ctx.globalCompositeOperation = 'difference';
  ctx.strokeStyle = '#ffffff';
  ctx.lineWidth = Math.max(1.2, Math.min(regionW, regionH) * .06);
  ctx.beginPath();
  ctx.rect(left, top, regionW, regionH);
  ctx.clip();
  if (keepClear) {
    ctx.beginPath();
    ctx.rect(left, top, regionW, regionH);
    ctx.rect(-10000, keepClear.top, 20000, keepClear.bottom - keepClear.top);
    ctx.clip('evenodd');
  }
  ctx.beginPath();
  for (let offset = -regionH - pitch; offset < regionW + pitch; offset += pitch) {
    ctx.moveTo(left + offset, top + regionH);
    ctx.lineTo(left + offset + regionH, top);
  }
  ctx.stroke();
  ctx.restore();
}

function drawBlocks(ctx: CanvasRenderingContext2D, blocks: Block[], time: number, ink: string, alpha: number, width: number, height: number, keepClear?: Band): void {
  ctx.save();
  ctx.fillStyle = ink;
  blocks.forEach((block, index) => {
    const entered = ease((time - index * .14) / .8);
    if (entered <= 0) return;
    const slide = 1 - entered;
    const x = block.x + block.from[0] * slide * width * .45;
    const y = block.y + block.from[1] * slide * height * .45;
    const level = alpha * Math.min(1, entered * 1.4);
    ctx.globalAlpha = level;
    ctx.fillRect(x, y, block.w, block.h);
    if (noise(renderSeed * 71 + index * 13) > .5) hatchBlock(ctx, x, y, block.w, block.h, level, renderSeed * 79 + index * 23, keepClear);
  });
  ctx.restore();
}

function drawField(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const settle = ease((time - 2.9) / 1.1);
  const driftX = .055 * width * settle;
  const driftY = -.045 * height * settle;
  const barWidth = width * .6;
  const barHeight = height * .15;
  const right = noise(renderSeed * 19 + 7) > .5;
  const blocks: Block[] = barRows.map((row, index) => ({
    x: (right ? width - barWidth * .5 : -barWidth * .5) + driftX + (1 - ease((time - index * .4) / .85)) * width * (right ? 1 : -1),
    y: row * height + driftY,
    w: barWidth,
    h: barHeight,
    from: [0, 0] as [number, number],
  })).filter((_, index) => ease((time - index * .4) / .85) > 0);
  ctx.save();
  ctx.globalAlpha = alpha;
  ctx.fillStyle = ink;
  blocks.forEach((block) => ctx.fillRect(block.x, block.y, block.w, block.h));
  ctx.restore();
  drawWord(ctx, width, height, text, height * .52 + driftY, renderSeed, time, alpha, compact);
}

function drawTower(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const stack = width * .86;
  const blockHeight = height * .115;
  const baseY = height;
  const blocks: Block[] = towers.map((index) => ({
    x: (width - stack * (1 - index * .155)) * .5,
    y: baseY - (index + 1) * blockHeight,
    w: stack * (1 - index * .155),
    h: blockHeight,
    from: [0, .5] as [number, number],
  }));
  const peakBand = wordBand(baseY - towers.length * blockHeight, width, height);
  ctx.save();
  ctx.fillStyle = ink;
  blocks.forEach((block, index) => {
    const rise = ease((time - index * .16) / .8);
    if (rise <= 0) return;
    const level = alpha * Math.min(1, rise * 1.3);
    ctx.globalAlpha = level;
    ctx.fillRect(block.x, block.y + (1 - rise) * block.h * .5, block.w, block.h);
    if (noise(renderSeed * 71 + index * 29) > .5) {
      hatchBlock(ctx, block.x, block.y + (1 - rise) * block.h * .5, block.w, block.h, level, renderSeed * 83 + index * 31, peakBand);
    }
  });
  ctx.restore();
  drawWord(ctx, width, height, text, baseY - towers.length * blockHeight, renderSeed + 3, time, alpha, compact);
}

function drawBubbles(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const size = Math.min(width, height);
  ctx.save();
  ctx.fillStyle = ink;
  const middle = height * .5;
  const clear = height * .12;
  bubbles.forEach((index) => {
    const grown = ease((time - index * .13) / .8);
    if (grown <= 0) return;
    const x = .12 + noise(renderSeed * 31 + index * 17 + 3) * .76;
    const y = .14 + noise(renderSeed * 37 + index * 23 + 9) * .72;
    const radius = (.06 + noise(renderSeed * 41 + index * 29 + 13) * .1) * size * (.7 + grown * .3);
    const centerY = y * height + (1 - grown) * (y - .5) * height * .3;
    if (Math.abs(centerY - middle) < clear + radius) return;
    ctx.globalAlpha = alpha * Math.min(1, grown * 1.4);
    ctx.beginPath();
    ctx.arc(x * width + (1 - grown) * (x - .5) * width * .3, centerY, radius, 0, Math.PI * 2);
    ctx.fill();
  });
  ctx.restore();
  drawWord(ctx, width, height, text, height * .5, renderSeed, time, alpha, compact);
}

function drawQuad(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const thickness = height * .17;
  const blocks: Block[] = [
    { x: 0, y: 0, w: width, h: thickness, from: [0, -1] },
    { x: 0, y: height - thickness, w: width, h: thickness, from: [0, 1] },
    { x: 0, y: thickness, w: thickness, h: height - thickness * 2, from: [-1, 0] },
    { x: width - thickness, y: thickness, w: thickness, h: height - thickness * 2, from: [1, 0] },
  ];
  drawBlocks(ctx, blocks, time, ink, alpha, width, height, wordBand(height * .5, width, height));
  drawWord(ctx, width, height, text, height * .5, renderSeed, time, alpha, compact, width - thickness * 2.6);
}

function drawGate(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const post = width * .15;
  const lintel = height * .2;
  const blocks: Block[] = [
    { x: 0, y: lintel, w: post, h: height - lintel, from: [-1, 0] },
    { x: width - post, y: lintel, w: post, h: height - lintel, from: [1, 0] },
    { x: 0, y: 0, w: width, h: lintel, from: [0, -1] },
  ];
  const middle = lintel + (height - lintel) * .5;
  drawBlocks(ctx, blocks, time, ink, alpha, width, height, wordBand(middle, width, height));
  drawWord(ctx, width, height, text, middle, renderSeed, time, alpha, compact, width - post * 2.6);
}

function drawBridge(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const deck = height * .13;
  const deckY = height * .36;
  const pier = width * .12;
  const blocks: Block[] = [
    { x: width * .2, y: deckY + deck, w: pier, h: height - deckY - deck, from: [0, 1] },
    { x: width * .68, y: deckY + deck, w: pier, h: height - deckY - deck, from: [0, 1] },
    { x: width * .06, y: deckY, w: width * .88, h: deck, from: [0, -1] },
  ];
  const middle = deckY + deck * .5;
  drawBlocks(ctx, blocks, time, ink, alpha, width, height, wordBand(middle, width, height));
  drawWord(ctx, width, height, text, middle, renderSeed, time, alpha, compact);
}

function drawTriangle(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  const baseY = height;
  const apexY = height * .16;
  const half = width * .42;
  const rise = ease((time - .15) / .95);
  if (rise > 0) {
    const apex = baseY - (baseY - apexY) * rise;
    ctx.save();
    ctx.globalAlpha = alpha * Math.min(1, rise * 1.3);
    ctx.fillStyle = ink;
    ctx.beginPath();
    ctx.moveTo(width * .5 - half * rise, baseY);
    ctx.lineTo(width * .5 + half * rise, baseY);
    ctx.lineTo(width * .5, apex);
    ctx.closePath();
    ctx.fill();
    ctx.restore();
  }
  drawWord(ctx, width, height, text, apexY + (baseY - apexY) * .72, renderSeed, time, alpha, compact);
}

function drawWave(ctx: CanvasRenderingContext2D, width: number, height: number, time: number, ink: string, alpha: number, text: string, compact: boolean): void {
  ctx.save();
  ctx.strokeStyle = ink;
  ctx.lineCap = 'round';
  [0, 1, 2, 3].forEach((index) => {
    const grown = ease((time - index * .16) / .9);
    if (grown <= 0) return;
    ctx.globalAlpha = alpha * Math.min(1, grown * 1.4);
    ctx.lineWidth = height * (.04 + noise(renderSeed * 21 + index * 3) * .02);
    const center = height * [.12, .32, .68, .88][index];
    const amplitude = height * (.045 + noise(renderSeed * 23 + index * 5) * .03) * grown;
    const phase = noise(renderSeed * 29 + index * 7) * Math.PI * 2;
    const wavelength = width * (.34 + noise(renderSeed * 31 + index * 11) * .3);
    ctx.beginPath();
    for (let x = -width * .12; x <= width * 1.12; x += width * .02) {
      const y = center + Math.sin(x / wavelength * Math.PI * 2 + phase) * amplitude;
      if (x <= -width * .12 + .001) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  });
  ctx.restore();
  drawWord(ctx, width, height, text, height * .5, renderSeed, time, alpha, compact);
}

const panels = [drawField, drawTower, drawBubbles, drawQuad, drawGate, drawBridge, drawTriangle, drawWave];
function panelFor(part: number): number {
  const count = panels.length;
  let pick = Math.floor(noise(props.active * 53 + part * 97 + 11) * count) % count;
  if (pick === lastPanel) pick = (pick + 1) % count;
  return pick;
}

function drawFrame(ctx: CanvasRenderingContext2D, width: number, height: number): void {
  const line = activeLine.value;
  const text = line?.text.trim() ?? '';
  if (!line || !text) return;
  const ink = inkColor();
  const next = props.lines[props.active + 1];
  const duration = Math.max(.6, Math.min(16, next ? next.time - line.time : 4));
  const base = Math.max(22, Math.min(width * .085, height * .17));
  const compact = isCredit(text);
  if (compact) {
    drawWord(ctx, width, height, text, height * .5 + Math.sin(elapsed * 1.1) * height * .014, props.active, panelSpan, 1, true);
    drawnPart = { text, kind: -1, time: panelSpan, seed: renderSeed };
    return;
  }
  const span = Math.max(1.6, duration);
  const parts = breakLine(text, base, width * .88);
  const slot = span / parts.length;
  const age = elapsed - panelStart;
  const index = Math.min(parts.length - 1, Math.max(0, Math.floor(age / slot)));
  const waiting = retired ? Math.max(0, retireFade - (elapsed - retired.at)) : 0;
  const hold = waiting * (panelSpan / span);
  const time = Math.min(panelSpan, Math.max(0, (age - index * slot) / slot * panelSpan - hold));
  if (props.customBackground) {
    const part = parts[index] ?? text;
    drawWord(ctx, width, height, part, height * .5, renderSeed, time, 1);
    drawnPart = { text: part, kind: -1, time, seed: renderSeed };
    return;
  }
  const lead = slot * .38;
  const towerAge = age - (slot - lead);
  const towerTime = Math.min(panelSpan, Math.max(0, towerAge) / slot * panelSpan);
  const towerAlpha = Math.min(1, Math.max(0, towerAge) / lead);
  const first = firstPanel;
  const second = secondPanel;
  drawRays(ctx, width, height, ink, 1);
  drawCrosses(ctx, width, height, sceneClock, ink, 1);
  if (index === 0) {
    const leaving = parts.length > 1 ? ease((time - (panelSpan - 1.1)) / 1.1) : 0;
    panels[first](ctx, width, height, time, ink, 1 - leaving, parts[0], compact);
    if (parts.length > 1 && towerAlpha > 0) panels[second](ctx, width, height, towerTime, ink, towerAlpha, parts[1], compact);
  } else {
    panels[second](ctx, width, height, towerTime, ink, 1, parts[1] ?? parts[0], compact);
  }
  drawnPart = { text: parts[index] ?? text, kind: index > 0 ? second : first, time, seed: renderSeed };
}

function draw(now: number): void {
  const element = canvas.value;
  const ctx = element?.getContext('2d');
  if (!element || !ctx) return;
  const width = element.clientWidth;
  const height = element.clientHeight;
  if (!width || !height) return;
  const delta = lastFrame ? Math.min(80, now - lastFrame) : 0;
  lastFrame = now;
  if (!reducedMotion.matches) elapsed += delta / 1000;
  const ratio = themePixelRatio(width, height, isMobile);
  const pixelWidth = Math.round(width * ratio);
  const pixelHeight = Math.round(height * ratio);
  const resized = element.width !== pixelWidth || element.height !== pixelHeight;
  if (reducedMotion.matches && staticRendered && !resized) return;
  if (resized) {
    element.width = pixelWidth;
    element.height = pixelHeight;
    // 画布尺寸变了，缓存的 pattern 必须重建。
    patternsInvalid = true;
  }
  const lineText = props.lines[props.active]?.text.trim() ?? '';
  if (panelLine !== props.active) {
    if (composeFor !== lineText) {
      if (drawnPart) retired = { ...drawnPart, at: elapsed };
      panelStart = elapsed;
      composeFor = lineText;
      firstPanel = panelFor(0);
      secondPanel = panelFor(1);
      if (secondPanel === firstPanel) secondPanel = (secondPanel + 1) % panels.length;
      lastPanel = secondPanel;
    }
    panelLine = props.active;
  }
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  const level = audioLevel();
  const time = elapsed;
  sceneClock = elapsed;
  sceneDelta = delta;
  const want = sectionIsDark(props.active) ? 1 : 0;
  const settled = elapsed - panelStart > 1.3;
  if (want !== toneTarget && settled) {
    toneFrom = tone;
    toneTarget = want;
    toneProgress = 0;
  }
  if (toneProgress < 1) {
    toneProgress = reducedMotion.matches ? 1 : Math.min(1, toneProgress + delta / 1600);
    const shaped = toneProgress * toneProgress * (3 - 2 * toneProgress);
    tone = toneFrom + (toneTarget - toneFrom) * shaped;
  }
  ctx.globalCompositeOperation = 'source-over';
  ctx.globalAlpha = 1;
  if (props.customBackground) {
    ctx.clearRect(0, 0, width, height);
  } else {
    const field = ctx.createLinearGradient(0, 0, 0, height);
    field.addColorStop(0, toneColor(fieldLight[0], fieldDark[0], tone));
    field.addColorStop(1, toneColor(fieldLight[1], fieldDark[1], tone));
    ctx.fillStyle = field;
    ctx.fillRect(0, 0, width, height);
    drawScreen(ctx, width, height, time, level, tone);
  }
  ctx.globalAlpha = 1;
  lyricHit = undefined;
  hitTime = undefined;
  if (!props.backgroundOnly) {
    if (retired) {
      const raw = Math.min(1, Math.max(0, (elapsed - retired.at) / retireFade));
      const fade = raw * raw * (3 - 2 * raw);
      if (raw >= 1) retired = undefined;
      else {
        const ink = inkColor();
        renderSeed = retired.seed;
        if (retired.kind >= 0 && !props.customBackground) panels[retired.kind](ctx, width, height, retired.time, ink, 1 - fade, retired.text, false);
        else drawWord(ctx, width, height, retired.text, height * .5, retired.seed, retired.time, 1 - fade, true);
      }
    }
    renderSeed = props.active;
    hitTime = activeLine.value?.time;
    drawFrame(ctx, width, height);
  }
  staticRendered = true;
}

const loop = useThemeLoop(draw, { isBackground: () => props.backgroundOnly });

onMounted(() => {
  loop.start();
});

onBeforeUnmount(() => {
  loop.stop();
});
</script>

<template>
  <div class="geometry-theme">
    <canvas ref="canvas" class="geometry-field" aria-hidden="true" @click="seekCanvasLyric"></canvas>
    <p class="sr-only">{{ activeLine?.text ?? '' }}</p>
  </div>
</template>

<style scoped>
.geometry-theme {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
}
.geometry-field {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
