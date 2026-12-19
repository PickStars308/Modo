<script setup lang="ts">
/// <reference lib="es2022.intl" />

import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeAnimation } from '../lib/themeAnimation';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  time?: number;
  trackDuration?: number;
  glowColor?: string;
  glowPerCharacter?: boolean;
  customBackground?: boolean;

  orbitAnchor?: 'tree' | 'beam';
}>();
defineEmits<{ seek: [time: number] }>();
const lyric = computed(() => props.lines[props.active]);
const canvas = ref<HTMLCanvasElement>();
const segmenter = typeof Intl.Segmenter === 'function' ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : undefined;
function characters(text: string) {
  return segmenter ? Array.from(segmenter.segment(text), item => item.segment) : Array.from(text);
}
const currentCharacters = computed(() => characters(lyric.value?.text ?? ''));
const motion = window.matchMedia('(prefers-reduced-motion: reduce)');
const tau = Math.PI * 2;
let seed = 261225;
function random() {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
  return seed / 4294967296;
}

type Point = { x: number; y: number; z: number };
type Spark = Point & { size: number; phase: number; color: string };
const nearbyStars: Spark[] = [];
const ground: Spark[] = [];
const ornaments = ['#ffc873', '#ffecba', '#f97b77', '#9de8d5'];
const sky = Array.from({ length: 170 }, () => [random(), random(), random()]);

function polar(radius: number, angle: number, y: number): Point {
  return { x: radius * Math.cos(angle), z: radius * Math.sin(angle), y };
}
function spark(point: Point, size: number, color: string): Spark {
  return { ...point, size, color, phase: random() * tau };
}
for (let i = 0; i < 2300; i++) {
  const radius = 19 * random() ** 1.15;
  ground.push(spark(polar(radius, random() * tau, 0), .4 + random() * 1.35,
    ornaments[random() < .77 ? 0 : 1]));
}
for (let i = 0; i < 42; i++) {
  const radius = 2.3 + 2.6 * random();
  const height = .3 + 4.9 * random() ** 1.65;
  nearbyStars.push(spark(polar(radius, random() * tau, height), .55 + random(), '#ffe0a1'));
}
const foliage = ['#153c36', '#226253', '#318373', '#55aa94', '#a1d5c0'];
const tree: (Spark & { lit?: boolean })[] = [];
for (let tier = 0; tier < 12; tier++) {
  const y = .66 + tier * .365;
  const reach = 2.12 * (1 - tier / 12);
  const branches = Math.round(14 - tier * .65);
  for (let branch = 0; branch < branches; branch++) {
    const angle = branch * tau / branches + tier * 2.4 + random() * .18;
    const length = reach * (.82 + random() * .22);
    for (let i = 0; i < 40; i++) {
      const t = Math.sqrt(random());
      const spread = (1 - t) * .68 * (random() - .5);
      const point = polar(length * t, angle + spread, y + .61 * (1 - t) + (random() - .5) * .34);
      tree.push(spark(point, .7 + random() * 1.9, foliage[Math.floor(random() * foliage.length)]));
    }
    if (random() < .76) {
      const bulb = spark(polar(length * .91, angle, y + .05), 1.4 + random(), ornaments[Math.floor(random() * ornaments.length)]);
      tree.push({ ...bulb, lit: true });
    }
  }
}
for (let i = 0; i < 220; i++) {
  const y = .07 + random() * 4.48;
  tree.push(spark(polar(.12 * (1 - y / 5) * Math.sqrt(random()), random() * tau, y),
    1.5 + random(), y < .82 ? '#9a6547' : '#255c49'));
}

const yaw = .46;
const pitch = .24;
const distance = 12.7;
let frame = 0;
let started: number | undefined;

watch(() => props.orbitAnchor, () => {
  started = undefined;
});
watch(() => props.backgroundOnly, (background) => {
  started = undefined;
  // 之前只停不启：歌词页关一次再打开（backgroundOnly true → false），
  // 循环停掉后没人再把它拉起来，画面就冻在最后一帧了。
  if (background) stopAnimation();
  else startAnimation();
  // 减少动态时循环不跑，但背景/前景切换后的那一帧静态画面也要重画
  if (motion.matches) { cancelAnimationFrame(frame); frame = requestAnimationFrame(tick); }
});
const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));

const orbit = computed(() => {
  const line = lyric.value;
  if (!line || props.time === undefined) return null;
  const next = props.lines[props.active + 1];
  const previous = props.lines[props.active - 1];
  const lastLength = previous ? clamp(line.time - previous.time, 2, 6) : 6;
  const trackEnd = props.trackDuration && props.trackDuration > line.time ? props.trackDuration : Infinity;
  const duration = Math.min(next?.time ?? line.time + lastLength, trackEnd) - line.time;
  if (duration <= 0) return null;
  const progress = clamp((props.time - line.time) / duration, 0, 1);
  const enterSec = clamp(duration * .1, .25, .5);
  const exitSec = clamp(duration * .22, .55, 1.3);
  let e = enterSec / duration;
  let x = exitSec / duration;
  if (e + x > .92) {
    const k = .92 / (e + x);
    e *= k;
    x *= k;
  }
  const smooth = (t: number) => t * t * (3 - 2 * t);
  const SWITCH_CCW = 4 * Math.PI / 180;
  const stop = Math.PI - SWITCH_CCW;
  const gap = Math.min(e, x);
  e = gap;
  x = gap;
  const easeIn = (t: number) => t * t;
  const easeOut = (t: number) => 1 - (1 - t) * (1 - t);
  const exitStart = 1 - x;
  const angle = progress < e
    ? stop + easeOut(clamp(progress / e, 0, 1)) * (Math.PI + SWITCH_CCW)
    : progress < exitStart
      ? 0
      : easeIn(clamp((progress - exitStart) / Math.max(x, 1e-6), 0, 1)) * stop;

  const fade = .2 + .8 * smooth(Math.min(
    clamp(progress / e, 0, 1),
    clamp((1 - progress) / Math.max(x, 1e-6), 0, 1),
  ));

  const arcNarrow = clamp((1 - fade) / .8, 0, 1);

  const readingEnd = 1;
  return {
    angle,

    fade,

    arcNarrow,
    timeFromStart: Math.max(0, props.time - line.time),
    timeToEnd: Math.max(0, line.time + duration - props.time),
    blendSeconds: Math.min(.18, duration * .06),

    progress: progress <= readingEnd ? progress / readingEnd : 1,
  };
});

const ringRadius = 3.7;
const ringTilt = .28;
const ringCenterHeight = 2.475;
const ringHalfWidth = .21;

let anchorMix = props.orbitAnchor === 'beam' ? 1 : 0;
let liveCenterHeight = ringCenterHeight;
let liveRadius = ringRadius + ringHalfWidth;
function updateAnchor(dt: number): void {
  const target = props.orbitAnchor === 'beam' ? 1 : 0;
  anchorMix += (target - anchorMix) * Math.min(1, dt * 5);
  if (Math.abs(target - anchorMix) < .001) anchorMix = target;
  liveCenterHeight = ringCenterHeight + (2.2 - ringCenterHeight) * anchorMix;
  liveRadius = ringRadius + (2.95 - ringRadius) * anchorMix + ringHalfWidth;
}
updateAnchor(1);
const lyricFonts = '"PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", system-ui, sans-serif';

const FIREWORK_COLORS = ['#ffd8a0', '#ffb347', '#ff8a7a', '#9be7c4', '#a7c8ff'];

function fireworkRandom(a: number, b: number): number {
  const value = Math.sin(a * 12.9898 + b * 78.233) * 43758.5453;
  return value - Math.floor(value);
}

function drawFireworks(ctx: CanvasRenderingContext2D, w: number, h: number, time: number): void {
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  for (let i = 0; i < 14; i += 1) {
    const period = 4.4 + (i % 4) * 1.3;
    const phase = ((time * (1 + i * .03) + i * 2.7) % period) / period;
    const x = (.14 + fireworkRandom(i, 1) * .72) * w;
    const groundY = h * .97;
    const apexY = h * (.14 + fireworkRandom(i, 2) * .26);
    const color = FIREWORK_COLORS[i % FIREWORK_COLORS.length];
    if (phase < .42) {
      const rise = phase / .42;
      const eased = 1 - (1 - rise) * (1 - rise);
      const y = groundY + (apexY - groundY) * eased;
      const sway = Math.sin(rise * 4 + i) * w * .008;
      const headGlow = ctx.createRadialGradient(x + sway * .4, y, 0, x + sway * .4, y, Math.max(3, h * .012));
      headGlow.addColorStop(0, '#fff6df');
      headGlow.addColorStop(.35, color + 'cc');
      headGlow.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.globalAlpha = .85;
      ctx.fillStyle = headGlow;
      ctx.beginPath();
      ctx.arc(x + sway * .4, y, Math.max(3, h * .012), 0, tau);
      ctx.fill();
      continue;
    }
    const age = (phase - .42) / .58;
    if (age > 1) continue;
    const fade = 1 - age;
    const cx = x;
    const cy = apexY;
    const count = 18;
    for (let k = 0; k < count; k += 1) {
      const angle = (k / count) * tau * 2 + i * .7 + fireworkRandom(i, k) * .4;
      const speed = h * (.14 + fireworkRandom(i, k + 9) * .13);
      const dist = speed * age * (1 - age * .32);
      const px = cx + Math.cos(angle) * dist;
      const py = cy + Math.sin(angle) * dist * .82 + h * .16 * age * age;
      const radius = Math.max(1.6, h * .0058 * fade);
      const dot = ctx.createRadialGradient(px, py, 0, px, py, radius);
      dot.addColorStop(0, color);
      dot.addColorStop(.5, color + '88');
      dot.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.globalAlpha = fade * (.95 - .55 * age);
      ctx.fillStyle = dot;
      ctx.beginPath();
      ctx.arc(px, py, radius, 0, tau);
      ctx.fill();
    }
    if (age < .2) {
      const flash = ctx.createRadialGradient(cx, cy, 0, cx, cy, h * .13);
      flash.addColorStop(0, color);
      flash.addColorStop(1, 'rgba(0, 0, 0, 0)');
      ctx.globalAlpha = (1 - age / .2) * .45;
      ctx.fillStyle = flash;
      ctx.beginPath();
      ctx.arc(cx, cy, h * .13, 0, tau);
      ctx.fill();
    }
  }
  ctx.restore();
}

function ringPoint(angle: number, radius: number, height: number): Point {
  const across = radius * Math.cos(angle) * Math.cos(ringTilt) - height * Math.sin(ringTilt);
  const depth = radius * Math.sin(angle);
  return {
    x: across * Math.cos(yaw) + depth * Math.sin(yaw),
    y: liveCenterHeight + radius * Math.cos(angle) * Math.sin(ringTilt) + height * Math.cos(ringTilt),
    z: -across * Math.sin(yaw) + depth * Math.cos(yaw),
  };
}

function render(ctx: CanvasRenderingContext2D, w: number, h: number, time: number) {
  const focal = Math.min(h * 1.39, w * 1.38);
  const sinYaw = Math.sin(yaw), cosYaw = Math.cos(yaw);
  const sinPitch = Math.sin(pitch), cosPitch = Math.cos(pitch);
  function project(point: Point) {
    const horizontal = point.x * cosYaw - point.z * sinYaw;
    const forward = point.x * sinYaw + point.z * cosYaw;
    const height = point.y - 2.5;
    const depth = distance - forward * cosPitch - height * sinPitch;
    const scale = focal / Math.max(depth, .01);
    return {
      x: w * .5 + horizontal * scale,
      y: h * .44 - (height * cosPitch - forward * sinPitch) * scale,
      depth, scale,
    };
  }
  function glow(x: number, y: number, radius: number, color: string) {
    const gradient = ctx.createRadialGradient(x, y, 0, x, y, radius);
    gradient.addColorStop(0, color);
    gradient.addColorStop(1, '#00000000');
    ctx.fillStyle = gradient;
    ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
  }
  const skyFade = ctx.createLinearGradient(0, 0, 0, h);
  skyFade.addColorStop(0, '#050b18');
  skyFade.addColorStop(.56, '#142b39');
  skyFade.addColorStop(1, '#091520');
  ctx.fillStyle = skyFade;
  ctx.fillRect(0, 0, w, h);
  glow(w * .5, h * .45, Math.max(w * .42, h * .43), '#43747e45');
  for (const [x, y, size] of sky) {
    ctx.globalAlpha = .22 + size * (.44 + .18 * Math.sin(time * .9 + x * tau));
    ctx.fillStyle = '#d7f4ff';

    ctx.fillRect(((x - yaw * .1 + 2) % 1) * w, (y * .78 + .06) * h, .5 + size, .5 + size);
  }
  ctx.globalAlpha = 1;
  drawFireworks(ctx, w, h, time);

  const base = project({ x: 0, y: 0, z: 0 });
  const patch = motion.matches ? 1 : clamp(time / 1.35, 0, 1);
  const groundLight = ctx.createLinearGradient(0, h * .44, 0, h);
  groundLight.addColorStop(0, '#e9a95800');
  groundLight.addColorStop(.46, '#e9a95832');
  groundLight.addColorStop(1, '#a26e3a3d');
  ctx.globalAlpha = patch;
  ctx.fillStyle = groundLight;
  ctx.fillRect(0, h * .44, w, h * .56);
  ctx.globalAlpha = 1;
  ctx.save();
  ctx.translate(base.x, base.y);
  ctx.scale(1, .12 + sinPitch * .82);
  glow(0, 0, Math.max(1, base.scale * 3.85 * patch), '#ffb95766');
  glow(0, 0, Math.max(1, base.scale * 1.2 * patch), '#ffe1a48a');
  ctx.restore();
  for (const point of ground) {
    if (Math.hypot(point.x, point.z) > 19 * patch) continue;
    const p = project(point);
    if (p.depth < 2 || p.x < -8 || p.x > w + 8 || p.y > h + 8) continue;
    const brightness = .34 + .25 * Math.sin(time * 2 + point.phase);
    ctx.globalAlpha = brightness * clamp(p.scale / 21, .35, 1);
    ctx.fillStyle = point.color;
    const size = clamp(point.size * p.scale / 55, .55, 3.5);
    ctx.fillRect(p.x, p.y, size, size);
    if (point.phase < .32) {
      ctx.fillRect(p.x - size * 2, p.y, size * 5, .65);
      ctx.fillRect(p.x, p.y - size * 2, .65, size * 5);
    }
  }
  ctx.globalAlpha = 1;

  for (const star of nearbyStars) {
    const p = project(star);
    const pulse = .5 + .5 * Math.sin(time * 1.15 + star.phase);
    const size = star.size * (1 + pulse * .55);
    ctx.globalAlpha = patch * (.18 + .46 * pulse);
    glow(p.x, p.y, size * 5, '#ffcb6766');
    ctx.fillStyle = star.color;
    ctx.fillRect(p.x - size * 1.7, p.y, size * 3.4, .75);
    ctx.fillRect(p.x, p.y - size * 1.7, .75, size * 3.4);
  }
  ctx.globalAlpha = 1;

  if (anchorMix < .995) {
    const growth = motion.matches ? 1 : clamp((time - .65) / 3.3, 0, 1);
    const grown = growth * (1 - anchorMix);
    const crown = 5.31 * (1 - (1 - grown) ** 2);
    const turn = motion.matches ? 0 : Math.max(0, time - .65) * tau / 32;
    const sinTurn = Math.sin(turn), cosTurn = Math.cos(turn);
    const branches = tree.filter(point => point.y <= crown).map(point => {
      const spread = clamp((crown - point.y) / .72, 0, 1);
      const p = project({
        x: (point.x * cosTurn - point.z * sinTurn) * spread,
        y: point.y,
        z: (point.x * sinTurn + point.z * cosTurn) * spread,
      });
      return { point, ...p };
    }).sort((a, b) => b.depth - a.depth);
    for (const { point, x, y, scale } of branches) {
      const size = clamp(point.size * scale / 51, .55, 5);
      if (point.lit) {
        const pulse = .8 + .2 * Math.sin(time * 2.2 + point.phase);
        glow(x, y, size * 4.5 * pulse, point.color + '70');
      }
      ctx.fillStyle = point.color;
      ctx.fillRect(x - size / 2, y - size / 2, size, point.lit ? size : size * .76);
    }
    if (grown > .86) {
      const star = project({ x: 0, y: 5.44, z: 0 });
      const size = star.scale * .28;
      ctx.globalAlpha = clamp((grown - .86) / .14, 0, 1);
      glow(star.x, star.y, size * 4.8, '#ffc97a8c');
      ctx.fillStyle = '#fff2bf';
      ctx.beginPath();
      for (let i = 0; i < 10; i++) {
        const angle = i * tau / 10 - Math.PI / 2;
        const radius = size * (i % 2 ? .41 : 1);
        ctx.lineTo(star.x + radius * Math.cos(angle), star.y + radius * Math.sin(angle));
      }
      ctx.closePath();
      ctx.fill();
      ctx.globalAlpha = 1;
    }
  }

  if (anchorMix > .005 && !props.backgroundOnly) {
    const starMix = anchorMix;
    const centerY = liveCenterHeight;
    const long = 5.1 * (.55 + .45 * starMix);
    const waist = .1;
    const short = 1.25 * (.55 + .45 * starMix);
    const origin = project({ x: 0, y: centerY, z: 0 });

    const spin = -Math.sin(Math.PI / 2) * .2;
    const spinCos = Math.cos(spin), spinSin = Math.sin(spin);
    const axis = (dy: number, dx: number) => {
      const point = project({ x: dx, y: centerY + dy, z: 0 });
      const cx = point.x - origin.x;
      const cy = point.y - origin.y;
      return { x: origin.x + cx * spinCos - cy * spinSin, y: origin.y + cx * spinSin + cy * spinCos };
    };
    const tipUp = axis(long, 0);
    const tipDown = axis(-long, 0);
    const tipLeft = axis(0, -short);
    const tipRight = axis(0, short);
    const nearUp = axis(waist, -waist);
    const nearRight = axis(waist, waist);
    const nearDown = axis(-waist, waist);
    const nearLeft = axis(-waist, -waist);
    ctx.save();
    ctx.globalAlpha = starMix;

    const starPath = () => {
      ctx.beginPath();
      ctx.moveTo(tipUp.x, tipUp.y);
      ctx.lineTo(nearRight.x, nearRight.y);
      ctx.lineTo(tipRight.x, tipRight.y);
      ctx.lineTo(nearDown.x, nearDown.y);
      ctx.lineTo(tipDown.x, tipDown.y);
      ctx.lineTo(nearLeft.x, nearLeft.y);
      ctx.lineTo(tipLeft.x, tipLeft.y);
      ctx.lineTo(nearUp.x, nearUp.y);
      ctx.closePath();
    };
    const span = Math.max(1, tipDown.y - tipUp.y);

    ctx.globalCompositeOperation = 'lighter';
    ctx.filter = `blur(${Math.max(6, span * .05).toFixed(1)}px)`;
    ctx.fillStyle = '#ffce7a66';
    starPath();
    ctx.fill();
    ctx.filter = `blur(${Math.max(14, span * .12).toFixed(1)}px)`;
    ctx.fillStyle = '#ffb4574d';
    starPath();
    ctx.fill();
    ctx.filter = 'none';
    glow(tipUp.x, (tipUp.y + tipDown.y) / 2, span * .52, '#ffab4a24');

    const midY = (tipUp.y + tipDown.y) / 2;
    const shrink = (point: { x: number; y: number }) => ({
      x: (point.x - tipUp.x) * .6 + tipUp.x,
      y: (point.y - midY) * .6 + midY,
    });
    const core = {
      up: shrink(tipUp), down: shrink(tipDown),
      left: shrink(tipLeft), right: shrink(tipRight),
      nearUp: shrink(nearUp), nearRight: shrink(nearRight),
      nearDown: shrink(nearDown), nearLeft: shrink(nearLeft),
    };
    ctx.globalCompositeOperation = 'source-over';
    ctx.beginPath();
    ctx.moveTo(core.up.x, core.up.y);
    ctx.lineTo(core.nearRight.x, core.nearRight.y);
    ctx.lineTo(core.right.x, core.right.y);
    ctx.lineTo(core.nearDown.x, core.nearDown.y);
    ctx.lineTo(core.down.x, core.down.y);
    ctx.lineTo(core.nearLeft.x, core.nearLeft.y);
    ctx.lineTo(core.left.x, core.left.y);
    ctx.lineTo(core.nearUp.x, core.nearUp.y);
    ctx.closePath();
    ctx.filter = `blur(${Math.max(2, span * .012).toFixed(1)}px)`;
    const coreGradient = ctx.createLinearGradient(core.up.x, core.up.y, core.down.x, core.down.y);
    coreGradient.addColorStop(0, '#fffaf0');
    coreGradient.addColorStop(.5, '#ffeecb');
    coreGradient.addColorStop(1, '#ffdda1');
    ctx.fillStyle = coreGradient;
    ctx.fill();
    ctx.filter = 'none';
    ctx.restore();
  }

  if (props.customBackground) ctx.clearRect(0, 0, w, h);
  const line = lyric.value;
  if (!props.backgroundOnly && line) {
    const position = motion.matches ? null : orbit.value;
    const center = Math.PI / 2 + (position?.angle ?? 0);
    const radius = liveRadius;
    const rimPoint = (angle: number) => project(ringPoint(angle, radius, 0));
    const anchor = rimPoint(center);
    const parent = canvas.value?.parentElement;
    parent?.style.setProperty('--lyric-x', anchor.x + 'px');
    parent?.style.setProperty('--lyric-y', anchor.y + 'px');

    const fontSize = clamp(Math.min(w * .082, h * .118), 26, 78);
    function drawLine(glyphs: string[], angleCenter: number, timing: typeof orbit.value, opacity = 1) {

      const tilt = -Math.sin(angleCenter) * .26;
      const count = glyphs.filter(glyph => glyph.trim()).length;
      const activePosition = clamp((timing?.progress ?? 1) * count - .5, 0, Math.max(0, count - 1));
      let characterIndex = -1;
      ctx.save();
      let width = 0;
      const marks = glyphs.map((glyph) => {
        if (glyph.trim()) characterIndex++;

        const size = fontSize;
        ctx.font = '700 ' + size + 'px ' + lyricFonts;
        const advance = ctx.measureText(glyph).width * 1.17 + fontSize * .12;
        const offset = width + advance / 2;
        width += advance;
        const proximity = glyph.trim() && (timing?.progress ?? 1) >= 0 ? Math.max(0, 1 - Math.abs(characterIndex - activePosition) / 1.45) : 0;
        const emphasis = proximity * proximity * (3 - 2 * proximity);
        return { glyph, size, offset, emphasis, characterIndex };
      });
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.lineJoin = 'round';
      ctx.fillStyle = '#fff3d7';

      const frontScale = rimPoint(Math.PI / 2).scale;
      const radiansPerPixel = 1 / (radius * frontScale);

      const visibleSpan = Math.PI * 1.2;

      const fit = Math.min(1, visibleSpan / Math.max(width * radiansPerPixel, 1e-4));

      const lineFade = timing?.fade ?? 1;

      const narrow = timing?.arcNarrow ?? 0;

      const textCenter = width / 2;
      let anchorOffset = textCenter;
      if ((timing?.progress ?? -1) >= 0 && count > 0) {
        const raw = clamp((timing?.progress ?? 0) * count - .5, 0, count - 1);
        const lower = Math.floor(raw);
        const upper = Math.min(lower + 1, count - 1);
        const frac = raw - lower;
        const offsetOf = (charIndex: number) =>
          marks.find(mark => mark.characterIndex === charIndex)?.offset;
        const from = offsetOf(lower);
        const to = offsetOf(upper);
        if (from !== undefined) {
          anchorOffset = to === undefined ? from : from + (to - from) * frac;
        }
      }

      anchorOffset += (textCenter - anchorOffset) * narrow;

      const twelve = Math.PI * 1.5;
      const backWeight = (angle: number) => {
        const d = Math.abs(Math.atan2(
          Math.sin(angle - twelve), Math.cos(angle - twelve)));
        const t = clamp(d / (Math.PI * .5), 0, 1);
        return t * t * (3 - 2 * t);
      };

      const nearTwelve = (angle: number) => {
        const d = Math.abs(Math.atan2(
          Math.sin(angle - twelve), Math.cos(angle - twelve)));
        const t = clamp(1 - d / (Math.PI * .5), 0, 1);
        return t * t * (3 - 2 * t);
      };
      const layers: {
        glyph: string; size: number; emphasis: number; index: number; weight: number;
        point: { x: number; y: number; scale: number; depth: number }; depth: number;
      }[] = [];
      marks.forEach((mark, index) => {
        const angle = angleCenter - (mark.offset - anchorOffset) * fit * radiansPerPixel;

        const arc = (1 - narrow) * backWeight(angle) + narrow * nearTwelve(angle);
        const weight = arc * lineFade;
        layers.push({
          glyph: mark.glyph, size: mark.size, index, weight,
          emphasis: mark.emphasis * weight,
          point: rimPoint(angle), depth: Math.sin(angle),
        });
      });
      layers.sort((a, b) => b.point.depth - a.point.depth || b.index - a.index);
      const glowCount = props.glowPerCharacter && !motion.matches
        ? Math.max(1, Math.floor(Math.max(0, (props.time ?? 0) - (lyric.value?.time ?? 0)) / .055) + 1)
        : glyphs.length;
      for (const { glyph, size, index, emphasis, weight, point, depth } of layers) {
        const depthSize = 1 + .08 * Math.max(depth, 0) + .33 * Math.min(depth, 0);
        const projectedSize = size * fit * point.scale / frontScale * depthSize * (1 + .17 * emphasis);

        ctx.globalAlpha = (.78 + .22 * depth) * opacity * weight;
        ctx.font = '700 ' + projectedSize + 'px ' + lyricFonts;
        ctx.save();
        ctx.translate(point.x, point.y);
        ctx.rotate(tilt);
        if (props.glowColor && index < glowCount) {
          ctx.shadowColor = props.glowColor;
          ctx.shadowBlur = Math.max(5, projectedSize * .3) * (canvas.value ? canvas.value.width / w : 1);
        }
        ctx.fillText(glyph, 0, 0);
        ctx.restore();
      }
      ctx.restore();
    }
    const timing = orbit.value;

    drawLine(currentCharacters.value, center, timing, 1);
  }
}

let lastView = '';
let lastFrame = 0;
const minFrameMs = isMobile ? 1000 / 30 : 1000 / 45;
const tick = (now: number) => {
  frame = 0;
  const element = canvas.value;
  const ctx = element?.getContext('2d');
  if (!element || !ctx || document.hidden) { lastFrame = 0; return; }
  if (lastFrame && now - lastFrame < minFrameMs) { frame = requestAnimationFrame(tick); return; }
  started ??= now;
  const dt = lastFrame ? Math.min(.1, (now - lastFrame) / 1000) : 0;
  lastFrame = now;
  updateAnchor(dt);
  const { clientWidth: w, clientHeight: h } = element;
  const ratio = themePixelRatio(w, h, isMobile);
  const still = motion.matches || props.backgroundOnly;
  const view = [w, h, ratio, still, props.backgroundOnly, props.customBackground, motion.matches ? [lyric.value?.text, orbit.value?.progress] : ''].join('/');
  if (w && h && (view !== lastView || !still)) {
    const width = Math.round(w * ratio), height = Math.round(h * ratio);
    if (element.width !== width || element.height !== height) { element.width = width; element.height = height; }
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    render(ctx, w, h, still ? 4 : (now - started) / 1000);
    lastView = view;
  }
  if (!motion.matches && !props.backgroundOnly) frame = requestAnimationFrame(tick);
};
const startAnimation = () => { if (!motion.matches && !props.backgroundOnly && !frame) frame = requestAnimationFrame(tick); };
const stopAnimation = () => { cancelAnimationFrame(frame); frame = 0; };
onMounted(() => { startAnimation(); });
useThemeAnimation(startAnimation, stopAnimation);
onBeforeUnmount(stopAnimation);
</script>

<template>
  <div class="christmas-scene theme-background-surface">
    <canvas ref="canvas" role="img" aria-label="" />
    <div v-if="!backgroundOnly && lyric" :key="active" class="christmas-lyric" role="button" tabindex="0" :data-lyric-seek="lyric.time">{{ lyric.text }}</div>
  </div>
</template>

<style scoped>
.christmas-scene {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: #050b18;
}

canvas {
  display: block;
  width: 100%;
  height: 100%;
}

.christmas-lyric {
  position: absolute;
  top: var(--lyric-y, 61%);
  left: var(--lyric-x, 50%);
  transform: translate(-50%, -50%);
  width: max-content;
  max-width: min(52%, 43rem);
  color: transparent;
  background: transparent;
  padding: .35em .7em;
  font-size: clamp(16px, 3vw, 32px);
  overflow-wrap: anywhere;
}

@media (prefers-reduced-motion: reduce) {
  .christmas-lyric {
    visibility: visible !important;
  }
}
</style>
