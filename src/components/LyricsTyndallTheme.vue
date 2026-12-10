<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import GlowLyricText from './GlowLyricText.vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

const props = defineProps<{
  time?: number;
  lines: { time: number; text: string }[];
  active: number;
  backgroundOnly?: boolean;
  customBackground?: boolean;
}>();
defineEmits<{ seek: [time: number] }>();
const canvas = ref<HTMLCanvasElement>();
const lyricButton = ref<HTMLDivElement>();
const lyric = computed(() => props.lines[props.active]);
const nextLyric = computed(() => props.lines[props.active + 1]);
function groupedSizes(text = ''): number[] {
  const glyphs = Array.from(text);
  let seed = 17;
  for (const glyph of glyphs) seed = Math.imul(seed, 31) + glyph.codePointAt(0)! | 0;
  const random = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  const sizes: number[] = [];
  const levels = [.66, .86, 1.08, 1.32];
  let level = Math.floor(random() * levels.length);
  while (sizes.length < glyphs.length) {
    const count = Math.min(glyphs.length - sizes.length, 1 + Math.floor(random() * 4));
    sizes.push(...Array<number>(count).fill(levels[level]));
    level = (level + 1 + Math.floor(random() * (levels.length - 1))) % levels.length;
  }
  return sizes;
}
const mainSizes = computed(() => groupedSizes(lyric.value?.text));
const previewSizes = computed(() => groupedSizes(nextLyric.value?.text));
const layouts = computed(() => props.lines.map(() => ({
  horizontal: Math.random() < .5, x: Math.random(), y: Math.random(),
})));
const horizontal = computed(() => layouts.value[props.active]?.horizontal ?? false);
const motion = matchMedia('(prefers-reduced-motion: reduce)');
const beamColor = '#ffffff';
const sparkles = Array.from({ length: 22 }, () => ({
  x: .04 + Math.random() * .92,
  y: .05 + Math.random() * .9,
  size: 3 + Math.random() ** 2 * 14,
  period: 2.4 + Math.random() * 4,
  phase: Math.random(),
}));

interface GlyphParticle {
  text: string;
  x: number;
  y: number;
  vx: number;
  vy: number;
  rotation: number;
  spin: number;
  size: number;
  color: string;
  opacity: number;
  fill: boolean;
  flight?: { heading: number; speed: number; phase: number; trail: { x: number; y: number }[] };
  born: number;
  life: number;
}
const sceneOrder = ['newton', 'stellar', 'slits', 'convex', 'guide', 'concave'] as const;
type LightScene = typeof sceneOrder[number] | 'tyndall';
let sceneIndex = 0;
interface LightBeam {
  scene: LightScene;
  originX: number;
  originY: number;
  targetX: number;
  targetY: number;
  spread: number;
  color: string;
  born: number;
  life: number;
  shift: number;
  phase: number;
}

const glyphs: GlyphParticle[] = [];
const beams: LightBeam[] = [];
let lastFrame = 0;
// Cached once per resize: reading clientWidth/clientHeight inside the frame loop forces a
// layout flush 60 times a second, which was the biggest cost in this theme.
let viewWidth = 0;
let viewHeight = 0;
let viewRatio = 1;
let viewContext: CanvasRenderingContext2D | null = null;
let fieldTime = 0;
let nextBurstAt = 1.1;
let nextSceneAt = 1.8;
let nextLyricBurstAt = 2.4;
let staticDirty = true;
let resizeObserver: ResizeObserver | undefined;

watch(() => [props.active, lyric.value?.text, props.backgroundOnly, props.customBackground], () => {
  staticDirty = true;
}, { flush: 'post' });
const onMotionChange = () => { staticDirty = true; };

const positions = new Map<string, { rect: DOMRect; size: number; angle: number }[]>();
watch(() => props.active, () => {
  positions.clear();
  canvas.value?.parentElement?.querySelectorAll<HTMLElement>('.tyndall-lyric, .upcoming').forEach(line => {
    positions.set(line.dataset.lineIndex!, Array.from(line.querySelectorAll('.lyric-glow-glyph'), glyph => {
      const style = getComputedStyle(glyph);
      return { rect: glyph.getBoundingClientRect(), angle: Number(line.dataset.angle ?? 0), size: Number(line.dataset.zoom ?? 1) * parseFloat(style.fontSize) * (parseFloat(style.scale) || 1) };
    }));
  });
});

function fadePrevious(element: Element, done: () => void): void {
  if (motion.matches) return done();
  const fades = Array.from(element.querySelectorAll('.lyric-glow-glyph'), (glyph, index) =>
    glyph.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 300, delay: Math.min(index * 30, 600), fill: 'forwards' }).finished);
  Promise.allSettled(fades).then(done);
}

function leaveCurrent(element: Element, done: () => void): void {
  if ((element as HTMLElement).dataset.lineIndex === String(props.active - 1)) return done();
  const stage = canvas.value?.getBoundingClientRect();
  if (motion.matches || !stage) return done();
  const heading = openHeading(element, stage);
  const letters = Array.from(element.querySelectorAll<HTMLElement>('.lyric-glow-glyph'));
  const flights = letters.map((letter, index) => {
    const rect = letter.getBoundingClientRect();
    const angle = heading + (Math.random() - .5) * 1.6;
    const reach = Math.min(stage.width, stage.height) * (.10 + Math.random() * .13);
    const x = Math.max(stage.left - rect.left, Math.min(stage.right - rect.right, Math.cos(angle) * reach));
    const y = Math.max(stage.top - rect.top, Math.min(stage.bottom - rect.bottom, Math.sin(angle) * reach));
    const bend = (Math.random() - .5) * reach * .7;
    const frames: Keyframe[] = Array.from({ length: 17 }, (_, sample) => {
      const t = sample / 16;
      const curve = bend * Math.sin(t * Math.PI * 2) * (1 - t);
      return { transform: `translate(${x * t - Math.sin(angle) * curve}px, ${y * t + Math.cos(angle) * curve}px)`,
        opacity: 1, offset: t * .68 };
    });
    frames.push({ transform: `translate(${x}px, ${y}px)`, opacity: 0, offset: 1 });
    return letter.animate(frames, { duration: 940, delay: 320 * index / Math.max(1, letters.length - 1),
      fill: 'forwards' }).finished;
  });
  Promise.allSettled(flights).then(done);
}

function movePrevious(element: Element): void {
  placePreview(element as HTMLElement);
  assembleLyric(element);
  if (!motion.matches) element.animate([{ opacity: 1 }, { opacity: .32 }], { duration: travelMs, easing: 'ease-in-out' });
}

const driftHeadings = new WeakMap<Element, number>();
function openHeading(line: Element, stage: DOMRect): number {
  const cached = driftHeadings.get(line);
  if (cached !== undefined) return cached;
  const rect = line.getBoundingClientRect();
  const centerX = rect.left + rect.width / 2;
  const centerY = rect.top + rect.height / 2;
  const neighbors = Array.from(line.parentElement?.querySelectorAll('[data-line-index]') ?? [])
    .filter(other => other !== line).map(other => other.getBoundingClientRect());
  let heading = 0;
  let best = -Infinity;
  for (let i = 0; i < 16; i++) {
    const angle = i * Math.PI / 8;
    const dx = Math.cos(angle), dy = Math.sin(angle);
    let score = 0;
    for (let step = 1; step <= 24; step++) {
      const distance = step * Math.min(stage.width, stage.height) / 32;
      const x = centerX + dx * distance, y = centerY + dy * distance;
      if (x < stage.left || x > stage.right || y < stage.top || y > stage.bottom) break;
      if (neighbors.some(other => x >= other.left && x <= other.right && y >= other.top && y <= other.bottom)) break;
      score += 1;
    }
    if (score > best) { best = score; heading = angle; }
  }
  driftHeadings.set(line, heading);
  return heading;
}

function driftAfterLanding(glyph: HTMLElement, delay: number, target = glyph.getBoundingClientRect()): void {
  if (motion.matches) return;
  const line = glyph.closest('[data-line-index]');
  const stage = canvas.value?.getBoundingClientRect();
  if (!line || !stage) return;
  const rect = line.getBoundingClientRect();
  const heading = openHeading(line, stage);
  const outwardX = target.left + target.width / 2 - (rect.left + rect.width / 2);
  const outwardY = target.top + target.height / 2 - (rect.top + rect.height / 2);
  const drift = Math.min(stage.width, stage.height) * .025;
  const dx = outwardX * .32 + Math.cos(heading) * drift;
  const dy = outwardY * .32 + Math.sin(heading) * drift;
  const x = Math.max(stage.left - target.left, Math.min(stage.right - target.right, dx));
  const y = Math.max(stage.top - target.top, Math.min(stage.bottom - target.bottom, dy));
  glyph.animate([
    { translate: '0px 0px' },
    { translate: `${x}px ${y}px` },
  ], {
    delay, duration: 4400,
    easing: 'ease-in-out', fill: 'forwards',
  });
}

let gathering: Animation[] = [];
function syncGathering(): void {
  const next = nextLyric.value;
  if (!next) return;
  const lead = Math.max(.1, Math.min(1.4, (next.time - (lyric.value?.time ?? 0)) * .65));
  const remaining = next.time - (props.time ?? lyric.value?.time ?? 0);
  const progress = Math.max(0, Math.min(1, (lead - remaining) / (lead * .8)));
  for (const animation of gathering) animation.currentTime = progress * 1000;
}
watch(() => props.time, syncGathering, { flush: 'post' });

const sentenceOffset = computed(() => {
  const layout = layouts.value[props.active];
  if (!layout) return {};
  return { left: (layout.x - .5) * 6 + '%', top: (layout.y - .5) * 6 + '%' };
});
function assemblePreview(element: Element): void {
  placePreview(element as HTMLElement);
  gathering = [];
  if (motion.matches) return;
  element.querySelectorAll<HTMLElement>('.lyric-glow-glyph').forEach(glyph => {
    const angle = Math.random() * Math.PI * 2;
    const radius = 12 + Math.random() * 18;
    const frames = Array.from({ length: 17 }, (_, step) => {
      const t = step / 16;
      const remaining = radius * (1 - t);
      return {
        left: `${Math.cos(angle + t * 2) * remaining}px`,
        top: `${Math.sin(angle + t * 2) * remaining}px`,
        opacity: .78 + .22 * t,
      };
    });
    const animation = glyph.animate(frames, { duration: 1000, fill: 'both' });
    animation.pause();
    gathering.push(animation);
  });
  syncGathering();
}

const previewOffsets = new WeakMap<HTMLElement, { x: number; y: number; angle: number }>();
function fitLyric(line: HTMLElement): void {
  line.style.removeProperty('font-size');
  let size = parseFloat(getComputedStyle(line).fontSize);
  for (let pass = 0; pass < 12 && line.clientWidth && line.clientHeight; pass++) {
    const ratio = Math.min(line.clientWidth / line.scrollWidth, line.clientHeight / line.scrollHeight);
    if (ratio >= .99 || size <= 8) break;
    size = Math.max(8, size * Math.min(.94, Math.sqrt(ratio)));
    line.style.fontSize = size + 'px';
  }
}

function placePreview(preview: HTMLElement): void {
  const stage = preview.parentElement;
  if (!stage) return;
  fitLyric(preview);
  const offset = previewOffsets.get(preview) ?? {
    x: Math.random(), y: Math.random(), angle: Math.random() * 160 - 80,
  };
  previewOffsets.set(preview, offset);
  const w = preview.offsetWidth, h = preview.offsetHeight;
  const origin = stage.getBoundingClientRect();
  const pad = Math.min(22, Math.min(origin.width, origin.height) * .035);
  let rooms = [{ l: 0, t: 0, r: origin.width, b: origin.height }];
  for (const other of Array.from(stage.querySelectorAll<HTMLElement>('[data-line-index]'))) {
    if (other === preview || (!other.classList.contains('tyndall-lyric') && !other.dataset.placed)) continue;
    const rect = other.getBoundingClientRect();
    const l = rect.left - origin.left - pad, r = rect.right - origin.left + pad;
    const t = rect.top - origin.top - pad, b = rect.bottom - origin.top + pad;
    rooms = rooms.flatMap(room => {
      if (room.r <= l || room.l >= r || room.b <= t || room.t >= b) return [room];
      return [{ ...room, r: l }, { ...room, l: r }, { ...room, b: t }, { ...room, t: b }]
        .filter(part => part.r > part.l && part.b > part.t);
    });
  }
  const side = preview.classList.contains('previous') ? .27 : -.27;
  const anchorX = origin.width * (.5 + (horizontal.value ? 0 : side) + (offset.x - .5) * .08);
  const anchorY = origin.height * (.5 + (horizontal.value ? side : 0) + (offset.y - .5) * .08);
  const candidates = [offset.angle, offset.angle * .4, 0, 90].flatMap((angle, preference) => {
    const r = angle * Math.PI / 180;
    const rw = Math.abs(w * Math.cos(r)) + Math.abs(h * Math.sin(r));
    const rh = Math.abs(h * Math.cos(r)) + Math.abs(w * Math.sin(r));
    return rooms.map(room => {
    const zoom = Math.min(1, (room.r - room.l) / rw, (room.b - room.t) / rh);
    const halfW = rw * zoom / 2, halfH = rh * zoom / 2;
    const x = Math.max(room.l + halfW, Math.min(room.r - halfW, anchorX));
    const y = Math.max(room.t + halfH, Math.min(room.b - halfH, anchorY));
    const distance = Math.hypot((x - anchorX) / origin.width, (y - anchorY) / origin.height);
    return { x, y, zoom, angle, score: distance + (1 - zoom) * 3 + preference * .025 };
    });
  });
  const best = candidates.sort((a, b) => a.score - b.score)[0];
  if (!best) return;
  const { zoom } = best;
  const left = best.x - w / 2;
  const top = best.y - h / 2;
  preview.dataset.placed = 'true';
  Object.assign(preview.style, { left: left + 'px', top: top + 'px', right: 'auto',
    transform: `rotate(${best.angle}deg) scale(${zoom})` });
  preview.dataset.angle = String(best.angle);
  preview.dataset.zoom = String(zoom);
}

const lyricTrails: { points: { x: number; y: number }[]; start: number }[] = [];
const travelMs = 840;
const tailMs = 720;

function drawLyricTrails(context: CanvasRenderingContext2D, now: number): void {
  context.save();
  context.strokeStyle = '#f2f6ff';
  context.lineWidth = 1.4;
  context.lineCap = 'round';
  for (let i = lyricTrails.length - 1; i >= 0; i--) {
    const { points, start } = lyricTrails[i];
    const elapsed = now - start;
    if (elapsed >= travelMs + tailMs || motion.matches) {
      lyricTrails.splice(i, 1);
      continue;
    }
    const step = travelMs / (points.length - 1);
    for (let j = 1; j < points.length; j++) {
      const age = elapsed - (j - 1) * step;
      if (age <= 0 || age >= tailMs) continue;
      const from = points[j - 1];
      const to = points[j];
      const part = Math.min(1, age / step);
      context.globalAlpha = .74 * (1 - age / tailMs);
      context.beginPath();
      context.moveTo(from.x, from.y);
      context.lineTo(from.x + part * (to.x - from.x), from.y + part * (to.y - from.y));
      context.stroke();
    }
  }
  context.restore();
}

function assembleLyric(element: Element): void {
  if (element.classList.contains('tyndall-lyric')) fitLyric(element as HTMLElement);
  const bounds = canvas.value?.getBoundingClientRect();
  if (motion.matches || !bounds?.width) return;
  const travel = bounds.width * .27;
  const rise = Math.min(bounds.width, bounds.height) * .12;
  const preview = positions.get((element as HTMLElement).dataset.lineIndex!);
  const characters = element.querySelectorAll<HTMLElement>('.lyric-glow-glyph');
  characters.forEach((character, index) => {
    if (!character.textContent?.trim()) return;
    const position = index / Math.max(1, characters.length - 1);
    const snapshot = preview?.[index];
    const source = snapshot?.rect;
    const angle = Number((element as HTMLElement).dataset.angle ?? 0);
    const radians = angle * Math.PI / 180;
    const zoom = Number((element as HTMLElement).dataset.zoom ?? 1);
    const initialScale = snapshot ? snapshot.size / zoom / parseFloat(getComputedStyle(character).fontSize) : .65;
    const target = character.getBoundingClientRect();
    const startX = source?.width
      ? source.left + source.width / 2 - target.left - target.width / 2
      : -travel * (.9 + position * .18);
    const startY = source?.height
      ? source.top + source.height / 2 - target.top - target.height / 2
      : rise * (position - .5) * .55;
    const phase = Math.random() * Math.PI * 2;
    const bend = rise * (.45 + Math.random() * .55);
    const path = Array.from({ length: 25 }, (_, sample) => {
      const t = sample / 24;
      const progress = t * t * (3 - 2 * t);
      const envelope = Math.sin(Math.PI * progress);
      const sideStep = envelope * bend * Math.cos(phase + progress * 6) * .48;
      const turn = envelope * bend * Math.sin(phase + progress * 6);
      return {
        left: `${startX * (1 - progress) + sideStep}px`,
        top: `${startY * (1 - progress) + turn}px`,
        scale: String(initialScale + (1 - initialScale) * progress),
        opacity: element.classList.contains('previous') ? 1 : .45 + .55 * progress,
      };
    });
    const withTrail = path.map((point, sample) => {
      const shadows = [1, 2, 3, 4].map(lag => {
        const past = path[Math.max(0, sample - lag)];
        const x = parseFloat(past.left) - parseFloat(point.left);
        const y = parseFloat(past.top) - parseFloat(point.top);
        const alpha = (5 - lag) * .07 * Math.sin(Math.PI * sample / (path.length - 1));
        return `${x}px ${y}px ${lag}px rgba(240,247,255,${alpha})`;
      });
      return { ...point, textShadow: shadows.join(', ') };
    });
    const delay = Math.min(index, 12) * 16;
    lyricTrails.push({
      start: performance.now() + delay,
      points: path.map(point => ({
        x: target.left - bounds.left + target.width / 2 + parseFloat(point.left),
        y: target.top - bounds.top + target.height / 2 + parseFloat(point.top),
      })),
    });
    const localPath = withTrail.map((point, index) => {
      const x = parseFloat(point.left), y = parseFloat(point.top);
      return { ...point, left: (x * Math.cos(radians) + y * Math.sin(radians)) / zoom + 'px',
        top: (y * Math.cos(radians) - x * Math.sin(radians)) / zoom + 'px',
        transform: `rotate(${((snapshot?.angle ?? angle) - angle) * (1 - index / (withTrail.length - 1))}deg)` };
    });
    character.animate(localPath, {
      duration: travelMs,
      delay,
      fill: 'backwards',
    });
    if (!element.classList.contains('previous')) driftAfterLanding(character, travelMs + delay, target);
  });
}

function drawRay(
  context: CanvasRenderingContext2D,
  width: number,
  height: number,
  originX: number,
  originY: number,
  targetX: number,
  targetY: number,
  spread: number,
  color: string,
  opacity: number,
  phase: number,
): void {
  const dx = targetX - originX;
  const dy = targetY - originY;
  const length = Math.hypot(dx, dy) || 1;
  const px = -dy / length;
  const py = dx / length;
  const reach = Math.max(2.2, Math.hypot(width, height) * 1.25 / length);
  const endX = originX + dx * reach;
  const endY = originY + dy * reach;
  const gradient = context.createLinearGradient(originX, originY, endX, endY);
  gradient.addColorStop(0, color);
  gradient.addColorStop(.25, `${color}e0`);
  gradient.addColorStop(.58, `${color}68`);
  gradient.addColorStop(1, `${color}00`);
  context.fillStyle = gradient;
  const unit = Math.min(width, height);
  for (const [scale, blur, strength] of [[1.55, .055, .28], [.8, .022, .42], [.29, .006, .62]]) {
    const edge = spread * scale;
    context.filter = `blur(${Math.max(2, unit * blur)}px)`;
    context.globalAlpha = opacity * strength;
    context.beginPath();
    context.moveTo(originX, originY);
    context.lineTo(endX + px * edge, endY + py * edge);
    context.lineTo(endX - px * edge, endY - py * edge);
    context.closePath();
    context.fill();
  }
  // Narrow folds undulate inside the cone like a curtain of light.
  context.filter = `blur(${Math.max(2, unit * .008)}px)`;
  for (let fold = -2; fold <= 2; fold += 1) {
    context.globalAlpha = opacity * (.12 + .07 * (2 - Math.abs(fold)));
    context.beginPath();
    context.moveTo(originX, originY);
    for (const side of [-1, 1]) {
      for (let sample = 1; sample <= 24; sample += 1) {
        const t = (side < 0 ? sample : 25 - sample) / 24;
        const wave = Math.sin(t * 8 - phase + fold * .65) * .15;
        const offset = spread * t * (fold * .25 + wave + side * .055);
        context.lineTo(originX + dx * reach * t + px * offset,
          originY + dy * reach * t + py * offset);
      }
    }
    context.closePath();
    context.fill();
  }
  context.globalAlpha = 1;
}

function drawOptics(ctx: CanvasRenderingContext2D, beam: LightBeam, unit: number, age: number): void {
  ctx.save();
  ctx.translate(beam.targetX, beam.targetY);
  ctx.rotate(Math.atan2(beam.targetY - beam.originY, beam.targetX - beam.originX)
    + .045 * Math.sin(age * .5 + beam.phase));
  ctx.scale(unit, unit);
  if (beam.scene === 'stellar') {
    const radius = .39 + .014 * Math.sin(age * 1.3);
    const halo = ctx.createRadialGradient(0, 0, 0, 0, 0, radius);
    halo.addColorStop(0, '#ffffff');
    halo.addColorStop(.065, '#fffffff2');
    halo.addColorStop(.085, '#ffffff75');
    halo.addColorStop(.25, '#ffffff29');
    halo.addColorStop(1, '#ffffff00');
    ctx.fillStyle = halo;
    ctx.fillRect(-radius, -radius, radius * 2, radius * 2);
    for (let i = 0; i < 16; i++) {
      ctx.rotate(Math.PI / 8);
      ctx.fillStyle = '#ffffff13';
      ctx.beginPath();
      ctx.moveTo(.026, -.008);
      ctx.quadraticCurveTo(.07, -.006, .12 + .045 * Math.sin(i * 4 + age), .012);
      ctx.lineTo(.026, .008);
      ctx.fill();
    }
  } else {
    const convex = beam.scene === 'convex';
    const edge = convex ? .009 : .037;
    const control = convex ? .075 : -.023;
    ctx.beginPath();
    ctx.moveTo(-edge, -.15);
    ctx.quadraticCurveTo(-control, 0, -edge, .15);
    ctx.lineTo(edge, .15);
    ctx.quadraticCurveTo(control, 0, edge, -.15);
    ctx.closePath();
    ctx.fillStyle = '#ffffff10';
    ctx.fill();
    ctx.lineWidth = .002;
    ctx.strokeStyle = '#ffffff85';
    ctx.stroke();
    const light = ctx.createLinearGradient(-.85, 0, .85, 0);
    light.addColorStop(0, '#ffffff00');
    light.addColorStop(.36, '#ffffff75');
    light.addColorStop(.65, '#ffffffa0');
    light.addColorStop(1, '#ffffff00');
    ctx.strokeStyle = light;
    ctx.beginPath();
    for (let i = -3; i <= 3; i++) {
      const y = i * .034;
      ctx.moveTo(-.85, y);
      ctx.lineTo(0, y);
      ctx.lineTo(.85, y * (convex ? -1.8 : 3.8));
    }
    ctx.stroke();
  }
  ctx.restore();
}

function drawLight(context: CanvasRenderingContext2D, width: number, height: number, now: number): void {
  context.save();
  context.globalCompositeOperation = 'screen';
  for (let index = beams.length - 1; index >= 0; index -= 1) {
    const beam = beams[index];
    const age = (now - beam.born) / 1000;
    if (age >= beam.life) {
      beams.splice(index, 1);
      continue;
    }
    const fadeIn = Math.min(1, age / .55);
    const fadeOut = Math.min(1, (beam.life - age) / 1.2);
    const opacity = Math.max(0, fadeIn * fadeOut);
    if (beam.scene !== 'tyndall') {
      context.globalAlpha = opacity * .8;
      if (beam.scene === 'newton' || beam.scene === 'slits' || beam.scene === 'guide') {
        drawExperiment(context, width, height, beam.scene);
      } else {
        drawOptics(context, beam, Math.min(width, height) * 1.35, age);
      }
      context.globalAlpha = 1;
      continue;
    }
    const shift = (Math.sin(age * .55 + beam.phase) - Math.sin(beam.phase)) * beam.shift;
    const dx = beam.targetX - beam.originX;
    const dy = beam.targetY - beam.originY;
    const length = Math.hypot(dx, dy) || 1;
    const px = -dy / length;
    const py = dx / length;
    drawRay(context, width, height,
      beam.originX,
      beam.originY,
      beam.targetX + px * shift,
      beam.targetY + py * shift,
      beam.spread,
      beam.color,
      .85 * opacity,
      age * .75 + beam.phase);

  }
  context.restore();
}

function spawnGlyphBurst(now: number, width: number, height: number, beam?: LightBeam): void {
  if (props.backgroundOnly) return;
  const candidates = beam
    ? props.lines.map(line => line.text.trim()).filter(Boolean)
    : [lyric.value?.text ?? ''];
  if (!candidates.length) return;
  const phrase = candidates[Math.floor(Math.random() * candidates.length)];
  const characters = Array.from(phrase).filter(character => character.trim() && !/[，。！？、；：,.!?;:'"“”‘’（）()\s]/u.test(character));
  if (!characters.length) return;
  const shuffled = characters.sort(() => Math.random() - .5);
  const amount = Math.min(shuffled.length, 3 + Math.floor(Math.random() * 4));
  const lyricBounds = beam ? undefined : lyricButton.value?.getBoundingClientRect();
  const canvasBounds = beam ? undefined : canvas.value?.getBoundingClientRect();
  if (!beam && (!lyricBounds || !canvasBounds)) return;
  const originX = beam?.originX ?? (lyricBounds && canvasBounds
    ? lyricBounds.left - canvasBounds.left + lyricBounds.width / 2 : width / 2);
  const originY = beam?.originY ?? (lyricBounds && canvasBounds
    ? lyricBounds.top - canvasBounds.top + lyricBounds.height / 2 : height / 2);
  const distance = beam ? Math.hypot(beam.targetX - originX, beam.targetY - originY) : Math.min(width, height) * .46;
  const baseAngle = beam ? Math.atan2(beam.targetY - originY, beam.targetX - originX) : Math.random() * Math.PI * 2;

  for (let index = 0; index < amount; index += 1) {
    const angle = baseAngle + (index - (amount - 1) / 2) * (.14 + Math.random() * .08);
    const speed = distance * (.75 + Math.random() * .4);
    glyphs.push({
      text: shuffled[index],
      x: originX + (Math.random() - .5) * 16,
      y: originY + (Math.random() - .5) * 12,
      vx: Math.cos(angle) * speed,
      vy: Math.sin(angle) * speed,
      rotation: (Math.random() - .5) * .25,
      spin: (Math.random() - .5) * .8,
      size: Math.max(62, Math.min(220, height * (.14 + Math.random() * .06), width * .32)),
      color: beam?.color ?? beamColor,
      opacity: beam ? .86 : .46,
      fill: !beam,
      born: now,
      life: 2.8 + Math.random() * 1.5,
    });
  }
}

function spawnBeamEvent(now: number, width: number, height: number, scene: LightScene): void {
  const count = scene === 'tyndall' && Math.random() > .68 ? 2 : 1;
  const sides = ['top', 'right', 'bottom', 'left'] as const;
  for (let index = 0; index < count; index += 1) {
    const side = sides[Math.floor(Math.random() * sides.length)];
    const targetX = width * (.22 + Math.random() * .56);
    const targetY = height * (.2 + Math.random() * .6);
    let originX = 0;
    let originY = 0;
    if (side === 'top') { originX = width * (Math.random() * 1.2 - .1); originY = -height * .16; }
    if (side === 'right') { originX = width * 1.16; originY = height * (Math.random() * 1.2 - .1); }
    if (side === 'bottom') { originX = width * (Math.random() * 1.2 - .1); originY = height * 1.16; }
    if (side === 'left') { originX = -width * .16; originY = height * (Math.random() * 1.2 - .1); }
    const beam: LightBeam = {
      scene,
      originX,
      originY,
      targetX,
      targetY,
      spread: Math.hypot(width, height) * (.12 + Math.random() * .11),
      color: beamColor,
      born: now,
      life: 6,
      shift: Math.min(width, height) * (.018 + Math.random() * .026),
      phase: Math.random() * Math.PI * 2,
    };
    beams.push(beam);
    if (scene === 'tyndall') spawnGlyphBurst(now, width, height, beam);
  }
}

function drawExperiment(ctx: CanvasRenderingContext2D, width: number, height: number,
  scene: 'newton' | 'slits' | 'guide'): void {
  const unit = Math.min(width, height);
  const index = scene === 'newton' ? 0 : scene === 'slits' ? 1 : 2;
    const phase = fieldTime * .19 + index * 2;
    ctx.save();
    ctx.translate(width * .5, height * .48);
    ctx.scale(unit * 2.35, unit * 2.35);
    ctx.rotate([-.27, .18, -.12][index]);
    ctx.globalAlpha *= .88 + .1 * Math.sin(phase);
    const mist = ctx.createRadialGradient(0, 0, 0, 0, 0, .24);
    mist.addColorStop(0, '#ffffff12');
    mist.addColorStop(.5, '#ffffff08');
    mist.addColorStop(1, '#ffffff00');
    ctx.fillStyle = mist;
    ctx.fillRect(-.24, -.24, .48, .48);
    ctx.lineWidth = .0013;
    if (index === 0) {
      // Equal increments in squared radius give Newton's rings their narrowing gaps.
      for (let ring = 1; ring <= 11; ring++) {
        ctx.strokeStyle = 'rgba(255,255,255,' + (.26 - ring * .015) + ')';
        ctx.beginPath();
        const radius = .047 * Math.sqrt(ring + .09 * Math.sin(phase));
        ctx.ellipse(0, 0, radius, radius * .73, 0, 0, 2 * Math.PI);
        ctx.stroke();
      }
    } else if (index === 1) {
      // Coherent wavefronts from the two openings meet on a striped screen.
      ctx.strokeStyle = '#ffffff47';
      for (const [top, bottom] of [[-.09, -.035], [-.025, .025], [.035, .09]]) {
        ctx.beginPath(); ctx.moveTo(-.13, top); ctx.lineTo(-.13, bottom); ctx.stroke();
      }
      ctx.strokeStyle = '#ffffff24';
      for (const slit of [-.03, .03]) {
        for (let wave = 0; wave < 8; wave++) {
          const radius = .031 * (wave + (fieldTime * .35) % 1) + .001;
          ctx.beginPath(); ctx.arc(-.13, slit, radius, -.4, .4); ctx.stroke();
        }
      }
      for (let fringe = -5; fringe <= 5; fringe++) {
        const alpha = .5 * Math.exp(-fringe * fringe / 10);
        ctx.fillStyle = 'rgba(255,255,255,' + alpha + ')';
        ctx.fillRect(.122, fringe * .018, .006, .008);
      }
    } else {
      // A narrow beam reflects between the parallel faces of a light guide.
      ctx.strokeStyle = '#ffffff33';
      for (const side of [-.047, .047]) {
        ctx.beginPath(); ctx.moveTo(-.19, side); ctx.lineTo(.19, side); ctx.stroke();
      }
      const ray = ctx.createLinearGradient(-.19, 0, .19, 0);
      ray.addColorStop(0, '#ffffff00');
      ray.addColorStop(.5 + .25 * Math.sin(phase), '#ffffff80');
      ray.addColorStop(1, '#ffffff00');
      ctx.strokeStyle = ray;
      ctx.beginPath(); ctx.moveTo(-.19, 0);
      for (let bounce = 0; bounce < 5; bounce++) {
        ctx.lineTo(-.152 + bounce * .076, bounce % 2 ? -.047 : .047);
      }
      ctx.lineTo(.19, 0); ctx.stroke();
    }
    ctx.restore();
}

function drawSparkles(context: CanvasRenderingContext2D, width: number, height: number): void {
  context.save();
  context.fillStyle = '#edf5ff';
  context.shadowColor = '#b0c9ff';
  context.shadowBlur = 8;
  const scale = Math.min(1, Math.min(width, height) / 620);
  for (const star of sparkles) {
    const cycle = (fieldTime / star.period + star.phase) % 1;
    const pulse = (.5 - .5 * Math.cos(cycle * Math.PI * 2)) ** 5;
    if (pulse < .02) continue;
    const x = star.x * width;
    const y = star.y * height;
    const radius = star.size * scale * (.6 + .4 * pulse);
    context.globalAlpha = pulse * .82;
    context.beginPath();
    for (let point = 0; point < 8; point += 1) {
      const angle = point * Math.PI / 4;
      const distance = radius * (point % 2 === 0 ? 1 : .21);
      context.lineTo(x + Math.cos(angle) * distance * .72, y + Math.sin(angle) * distance);
    }
    context.closePath();
    context.fill();
  }
  context.restore();
}

function drawGlyphs(context: CanvasRenderingContext2D, now: number, delta: number): void {
  if (props.backgroundOnly || motion.matches) return;
  context.save();
  context.textAlign = 'center';
  context.textBaseline = 'middle';
  context.lineJoin = 'round';
  for (let index = glyphs.length - 1; index >= 0; index -= 1) {
    const glyph = glyphs[index];
    const age = (now - glyph.born) / 1000;
    if (age >= glyph.life) {
      glyphs.splice(index, 1);
      continue;
    }
    const flight = glyph.flight;
    if (flight) {
      flight.heading += Math.sin(age * 7 + flight.phase) * 5.5 * delta;
      glyph.vx = Math.cos(flight.heading) * flight.speed;
      glyph.vy = Math.sin(flight.heading) * flight.speed;
      flight.trail.push({ x: glyph.x, y: glyph.y });
      if (flight.trail.length > 15) flight.trail.shift();
      context.strokeStyle = glyph.color;
      context.lineWidth = 1.25;
      for (let point = 1; point < flight.trail.length; point += 1) {
        const from = flight.trail[point - 1];
        const to = flight.trail[point];
        context.globalAlpha = .55 * (point / flight.trail.length) * (1 - age / glyph.life);
        context.beginPath();
        context.moveTo(from.x, from.y);
        context.lineTo(to.x, to.y);
        context.stroke();
      }
    }
    glyph.x += glyph.vx * delta;
    glyph.y += glyph.vy * delta;
    glyph.vx *= Math.pow(.985, delta * 60);
    glyph.vy *= Math.pow(.985, delta * 60);
    glyph.rotation += glyph.spin * delta;
    const fade = Math.min(1, flight ? 1 : age / .18, (glyph.life - age) / .75);
    context.save();
    context.translate(glyph.x, glyph.y);
    context.rotate(glyph.rotation);
    context.font = `600 ${glyph.size}px "Noto Sans SC", "Microsoft YaHei", sans-serif`;
    context.globalAlpha = Math.max(0, fade) * glyph.opacity;
    context.strokeStyle = glyph.color;
    context.lineWidth = Math.min(1.6, glyph.size * .014);
    context.shadowColor = glyph.color;
    context.shadowBlur = 12;
    context.strokeText(glyph.text, 0, 0);
    if (glyph.fill) {
      context.shadowBlur = 0;
      context.globalAlpha *= .24;
      context.fillStyle = glyph.color;
      context.fillText(glyph.text, 0, 0);
    }
    context.restore();
  }
  context.restore();
}

function measure(): void {
  const element = canvas.value;
  if (!element) return;
  const width = element.clientWidth;
  const height = element.clientHeight;
  if (!width || !height) return;
  viewWidth = width;
  viewHeight = height;
  viewRatio = themePixelRatio(width, height, isMobile);
  viewContext = element.getContext('2d');
}

function paint(now: number): void {
  const delta = lastFrame ? Math.min(.04, (now - lastFrame) / 1000) : 0;
  lastFrame = now;
  const element = canvas.value;
  const context = viewContext;
  if (!element || !context || !viewWidth || !viewHeight) return;
  const width = viewWidth;
  const height = viewHeight;
  const ratio = viewRatio;
  const pixelWidth = Math.round(width * ratio);
  const pixelHeight = Math.round(height * ratio);
  const resized = element.width !== pixelWidth || element.height !== pixelHeight;
  if (motion.matches && !resized && !staticDirty) return;
  if (resized) {
    element.width = pixelWidth;
    element.height = pixelHeight;
  }
  staticDirty = false;
  if (!motion.matches) fieldTime += delta;
  if (!props.customBackground && !motion.matches && fieldTime >= nextBurstAt) {
    spawnBeamEvent(now, width, height, 'tyndall');
    nextBurstAt = fieldTime + 5 + Math.random() * .6;
  }
  if (!props.customBackground && !motion.matches && fieldTime >= nextSceneAt) {
    spawnBeamEvent(now, width, height, sceneOrder[sceneIndex]);
    sceneIndex = (sceneIndex + 1) % sceneOrder.length;
    nextSceneAt = fieldTime + 6;
  }
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  if (!props.customBackground && !motion.matches && !props.backgroundOnly && lyric.value && fieldTime >= nextLyricBurstAt) {
    spawnGlyphBurst(now, width, height);
    nextLyricBurstAt = fieldTime + 3.5 + Math.random() * 4;
  }
  context.clearRect(0, 0, width, height);
  if (!props.customBackground) {
    drawLight(context, width, height, now);
    drawSparkles(context, width, height);
    drawGlyphs(context, now, delta);
  }
  if (!props.backgroundOnly) drawLyricTrails(context, now);
  context.globalAlpha = 1;
}

const loop = useThemeLoop(paint, { isBackground: () => props.backgroundOnly });

onMounted(() => {
  if (lyricButton.value) fitLyric(lyricButton.value);
  canvas.value?.parentElement?.querySelectorAll<HTMLElement>('.tyndall-lyric .lyric-glow-glyph, .previous .lyric-glow-glyph')
    .forEach(glyph => driftAfterLanding(glyph, 0));
  const preview = canvas.value?.parentElement?.querySelector('.upcoming');
  if (preview) assemblePreview(preview);
  const previous = canvas.value?.parentElement?.querySelector('.previous');
  if (previous) placePreview(previous as HTMLElement);
  resizeObserver = new ResizeObserver(() => {
    staticDirty = true;
    measure();
    if (lyricButton.value) fitLyric(lyricButton.value);
    canvas.value?.parentElement?.querySelectorAll<HTMLElement>('.tyndall-next').forEach(placePreview);
  });
  if (canvas.value) resizeObserver.observe(canvas.value);
  motion.addEventListener('change', onMotionChange);
  measure();
  loop.start();
});
onBeforeUnmount(() => {
  motion.removeEventListener('change', onMotionChange);
  resizeObserver?.disconnect();
  loop.stop();
});
</script>

<template>
  <div class="tyndall-theme theme-background-surface">
    <div v-if="!backgroundOnly" class="tyndall-stage">
      <Transition name="tyndall-lyric" :duration="{ enter: motion.matches ? 0 : 1040, leave: 1260 }"
        @enter="assembleLyric" @leave="leaveCurrent">
        <div v-if="lyric" :key="active" ref="lyricButton" class="tyndall-lyric" role="button" tabindex="0" :data-lyric-seek="lyric.time"
          :data-line-index="active"
          :style="sentenceOffset"
          :class="{ horizontal }">
          <GlowLyricText :text="lyric.text || '♪'" :sizes="mainSizes" />
        </div>
      </Transition>
      <Transition :css="false" @enter="movePrevious" @leave="fadePrevious">
        <span v-if="lines[active - 1]" :key="active - 1" :data-line-index="active - 1" class="tyndall-next previous" :class="{ horizontal }"
          role="button" tabindex="0" :data-lyric-seek="lines[active - 1].time">
          <GlowLyricText :text="lines[active - 1].text" :sizes="groupedSizes(lines[active - 1].text)" />
        </span>
      </Transition>
      <Transition name="tyndall-next" @enter="assemblePreview">
        <span v-if="nextLyric?.text" :key="active + 1" :data-line-index="active + 1" class="tyndall-next upcoming" :class="{ horizontal }"
          role="button" tabindex="0" :data-lyric-seek="nextLyric.time">
          <GlowLyricText :text="nextLyric.text" :sizes="previewSizes" />
        </span>
      </Transition>
    </div>
    <canvas ref="canvas" class="tyndall-canvas" aria-hidden="true" />
  </div>
</template>

<style scoped>
.tyndall-theme {
  position: relative; width: 100%; height: 100%; overflow: hidden; isolation: isolate; background: #080a12;
}
.tyndall-stage, .tyndall-canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
.tyndall-stage {
  z-index: 0; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); place-items: center;
  box-sizing: border-box; padding: 7vh 3vw 12vh;
}
.tyndall-canvas { z-index: 1; pointer-events: none; }
.tyndall-lyric {
  position: relative;
  grid-area: 1 / 1; max-width: 42%; max-height: 100%; overflow: auto;
  writing-mode: vertical-rl; text-orientation: mixed;
  padding: .24em .36em; border: 0; background: transparent; color: #f5f1e9;
  font: 700 clamp(20px, min(7vw, 9vh), 76px)/1.33 system-ui, sans-serif;
  letter-spacing: .12em; white-space: normal; overflow-wrap: anywhere; text-align: center;
  text-shadow: 0 2px 10px #06080ddd, 0 0 28px #a4bcdf44;
}
.tyndall-next {
  position: absolute; top: 47%; right: 74%; transform: translateY(-50%);
  writing-mode: vertical-rl; text-orientation: mixed;
  max-height: 86%; max-width: 32%; overflow: auto;
  color: #f5f1e9; opacity: .45;
  font: 600 clamp(30px, min(9.4vw, 11.8vh), 98px)/1.3 system-ui, sans-serif;
  letter-spacing: .12em; white-space: normal; overflow-wrap: anywhere;
}
.tyndall-lyric.horizontal, .tyndall-next.horizontal { writing-mode: horizontal-tb; }
.tyndall-lyric.horizontal { max-width: 100%; max-height: 53%; }
.tyndall-next.horizontal {
  top: 77%; right: auto; left: 50%; transform: translate(-50%, -50%);
  width: max-content; max-width: 82%; max-height: 32%; text-align: center;
}
.tyndall-stage :deep(.lyric-glow-glyph) { position: relative; display: inline-block; rotate: -1deg; }
.tyndall-stage :deep(.lyric-glow-glyph:nth-child(3n + 1)) { rotate: 2deg; }
.tyndall-stage :deep(.lyric-glow-glyph:nth-child(4n + 2)) { rotate: -3deg; }
.tyndall-stage :deep(.lyric-glow-glyph:nth-child(5n)) { rotate: 1deg; }
.tyndall-stage .tyndall-lyric, .tyndall-stage .tyndall-next { overflow: visible; }
.tyndall-next.previous { opacity: .32; overflow: visible; }
.tyndall-lyric-leave-active { transition: opacity .1s linear; pointer-events: none; }
.tyndall-lyric-leave-to { overflow: visible; }
.tyndall-next-enter-active { transition: opacity .48s ease .25s; }
.tyndall-next-enter-from { opacity: 0; }
.tyndall-next-leave-active { display: none; }
@media (prefers-reduced-motion: reduce) {
  .tyndall-lyric-enter-active, .tyndall-lyric-leave-active { animation: none; }
  .tyndall-lyric-leave-active { transition: none; }
  .tyndall-next-enter-active { transition: none; }
}
</style>
