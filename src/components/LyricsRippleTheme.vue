<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from '../lib/liquidGlassSurface';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { createRippleRenderer } from '../lib/rippleRenderer';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  time: number;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const canvas = ref<HTMLCanvasElement | null>(null);
const surfaceCanvas = ref<HTMLCanvasElement | null>(null);
const overlayCanvas = ref<HTMLCanvasElement | null>(null);
let renderer: ReturnType<typeof createRippleRenderer> = null;
interface Wave { born: number; strength: number; x: number; z: number; rain?: boolean }
interface Raindrop { x: number; z: number; landsAt: number }
const fallDuration = 1100;
const minRainInterval = 3200;
const rainIntervalRange = 3600;
let nextRain = performance.now() + 900 + Math.random() * 2200;
let drop: Raindrop | undefined;
let waves: Wave[] = [];
let lastFrame = 0;
const fps = ref(0);
const frameTime = ref(0);
let fpsLast = 0;
let fpsSpan = 0;
let fpsFrames = 0;
let costSum = 0;
let costCount = 0;
let lastBeat = 0;
let voiceLevel = 0;
let voiceAverage = 0;
let average = 0;
let trebleEnergy = 0;
let trebleAverage = 0;
let previousTreble = 0;
let lastTrebleBeat = 0;
let previousBass = 0;
let lastAnalysis = 0;
let bassLevel = 0;
let highLevel = 0;
let highPeak = .08;
let rotation = 0;
let bins = new Uint8Array(new ArrayBuffer(0));
interface Star { x: number; y: number; alpha: number; radius: number; phase: number; speed: number }
let stars: Star[] = [];
let starWidth = 0;
let starHeight = 0;
let gridColumns = 0;
// Vertex order points outward on every face, including the underside.
const tileFaces = [
  { vertices: [0, 1, 2, 3], light: 1 },
  { vertices: [5, 4, 7, 6], light: .45 },
  { vertices: [1, 0, 4, 5], light: .69 },
  { vertices: [2, 1, 5, 6], light: .57 },
  { vertices: [3, 2, 6, 7], light: .69 },
  { vertices: [0, 3, 7, 4], light: .57 },
];
let cells: { x: number; z: number; noise: number; radius: number; centralWeight: number; depth: number }[] = [];
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
type Color = [number, number, number];
const fallback: [Color, Color] = [[110, 125, 135], [220, 240, 250]];
let palette: [Color, Color] = fallback;

function lyricTint(color: Color): string {
  return `rgb(${color.map((value) => Math.round(value * .35 + 255 * .65)).join(', ')})`;
}

function accentTint(color: Color): string {
  const channels = color.map((value) => value / 255);
  const max = Math.max(...channels);
  const min = Math.min(...channels);
  const delta = max - min;
  const lightness = (max + min) / 2;
  let hue = 210;
  if (delta > .001) {
    if (max === channels[0]) hue = (channels[1] - channels[2]) / delta + (channels[1] < channels[2] ? 6 : 0);
    else if (max === channels[1]) hue = (channels[2] - channels[0]) / delta + 2;
    else hue = (channels[0] - channels[1]) / delta + 4;
    hue *= 60;
  }
  const saturation = delta > .001
    ? Math.min(1, delta / Math.max(.001, 1 - Math.abs(2 * lightness - 1)))
    : .12;
  return `hsl(${Math.round(hue)} ${Math.round(Math.min(1, saturation * .8 + .2) * 100)}% 70%)`;
}

const lyricColor = ref(lyricTint(fallback[1]));
const lyricAccent = ref(accentTint(fallback[1]));
const SCALE_KEY = 'modo.rippleLyricScale';
const lyricScale = ref(Math.min(2, Math.max(.7, Number(localStorage.getItem(SCALE_KEY)) || 1)));
const viewCenter = ref<number | null>(null);
let wheelDelta = 0;

const visibleLines = computed(() => {
  const count = props.lines.length;
  const center = Math.min(Math.max(viewCenter.value ?? props.active, 0), Math.max(0, count - 1));
  return [-2, -1, 0, 1, 2].map((offset) => {
    const index = center + offset;
    return { offset, index, line: props.lines[index], active: index === props.active };
  });
});

const activeMetrics = computed(() => {
  const line = props.lines[props.active];
  if (!line) return { chars: [] as { char: string; index: number }[], total: 0 };
  let total = 0;
  const chars = Array.from(line.text).map((char) => {
    const readable = !/[\s\p{P}]/u.test(char);
    const index = readable ? total++ : Math.max(0, total - 1);
    return { char, index };
  });
  return { chars, total };
});
const activeCharacters = computed(() => activeMetrics.value.chars);

const readCount = computed(() => {
  const line = props.lines[props.active];
  const total = activeMetrics.value.total;
  if (!line || !total) return 0;
  const next = props.lines[props.active + 1];
  const gap = next ? next.time - line.time : 4;
  const sung = Math.min(8, Math.max(1.5, total * .3));
  const duration = Math.max(.6, Math.min(gap > 0 ? gap : 4, sung));
  const progress = Math.min(1, Math.max(0, (props.time - line.time) / duration));
  return Math.round(progress * total);
});

function onWheel(event: WheelEvent): void {
  if (event.ctrlKey) {
    lyricScale.value = Math.min(2, Math.max(.7, lyricScale.value - Math.sign(event.deltaY) * .08));
    localStorage.setItem(SCALE_KEY, String(lyricScale.value));
    return;
  }
  if (!props.lines.length) return;
  wheelDelta += event.deltaY;
  const steps = Math.trunc(wheelDelta / 90);
  if (!steps) return;
  wheelDelta -= steps * 90;
  const base = viewCenter.value ?? props.active;
  viewCenter.value = Math.min(Math.max(base + steps, 0), props.lines.length - 1);
}

watch(() => props.lines, () => {
  viewCenter.value = null;
  wheelDelta = 0;
});

watch(() => props.cover, (source, _, onCleanup) => {
  palette = fallback;
  lyricColor.value = lyricTint(fallback[1]);
  lyricAccent.value = accentTint(fallback[1]);
  if (!source) return;
  const image = new Image();
  image.crossOrigin = 'anonymous';
  let cancelled = false;
  onCleanup(() => { cancelled = true; image.onload = null; image.onerror = null; });
  image.onload = () => {
    if (cancelled) return;
    const sample = document.createElement('canvas');
    sample.width = sample.height = 48;
    const context = sample.getContext('2d', { willReadFrequently: true });
    if (!context) return;
    try {
      context.drawImage(image, 0, 0, 48, 48);
      const pixels = context.getImageData(0, 0, 48, 48).data;
      const buckets = new Map<number, { sum: Color; count: number }>();
      for (let index = 0; index < pixels.length; index += 4) {
        const r = pixels[index], g = pixels[index + 1], b = pixels[index + 2];
        if (pixels[index + 3] < 128 || Math.max(r, g, b) < 18) continue;
        const key = (r >> 5) * 64 + (g >> 5) * 8 + (b >> 5);
        const bucket = buckets.get(key) ?? { sum: [0, 0, 0] as Color, count: 0 };
        bucket.sum[0] += r;
        bucket.sum[1] += g;
        bucket.sum[2] += b;
        bucket.count++;
        buckets.set(key, bucket);
      }
      const colors = [...buckets.values()].map(bucket => ({
        color: bucket.sum.map(value => value / bucket.count) as Color,
        count: bucket.count,
      })).sort((a, b) => b.count - a.count);
      const primary = colors[0]?.color;
      if (!primary) return;
      const secondary = colors.slice(1).sort((a, b) => {
        const score = (entry: typeof a) => entry.count * Math.hypot(
          entry.color[0] - primary[0], entry.color[1] - primary[1], entry.color[2] - primary[2],
        );
        return score(b) - score(a);
      })[0]?.color ?? primary;
      palette = [primary, secondary];
      lyricColor.value = lyricTint(secondary);
      lyricAccent.value = accentTint(secondary);
    } catch {
      palette = fallback;
      lyricColor.value = lyricTint(fallback[1]);
      lyricAccent.value = accentTint(fallback[1]);
    }
  };
  image.src = source;
}, { immediate: true });

function draw(now: number): void {
  if (document.hidden) {
    fpsLast = 0;
    fpsSpan = 0;
    fpsFrames = 0;
    costSum = 0;
    costCount = 0;
    return;
  }
  if (now - lastFrame < (renderer ? 1000 / 60 - 1 : 1000 / 30)) return;
  const elapsed = lastFrame ? Math.min(100, now - lastFrame) : 0;
  lastFrame = now;
  if (!reducedMotion) rotation += elapsed * Math.PI * 2 / 90000;
  const target = canvas.value;
  const context = target?.getContext('2d');
  const overlay = overlayCanvas.value;
  const foreground = overlay?.getContext('2d');
  if (!target || !context || !overlay || !foreground) return;
  const width = target.clientWidth;
  const height = target.clientHeight;
  if (!width || !height) return;
  const started = performance.now();
  const ratio = themePixelRatio(width, height, isMobile);
  if (target.width !== Math.round(width * ratio) || target.height !== Math.round(height * ratio)) {
    target.width = Math.round(width * ratio);
    target.height = Math.round(height * ratio);
  }
  if (overlay.width !== target.width || overlay.height !== target.height) {
    overlay.width = target.width;
    overlay.height = target.height;
  }
  foreground.setTransform(ratio, 0, 0, ratio, 0, 0);
  foreground.clearRect(0, 0, width, height);
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  if (starWidth !== width || starHeight !== height) {
    starWidth = width;
    starHeight = height;
    const count = Math.min(1000, Math.max(140, Math.round(width * height / 1100)));
    stars = Array.from({ length: count }, () => {
      const size = Math.random();
      return {
        x: Math.random(),
        y: Math.random(),
        alpha: .22 + Math.random() ** 1.6 * .7,
        radius: .4 + size * size * 1.8,
        phase: Math.random() * Math.PI * 2,
        speed: .0005 + Math.random() * .0013,
      };
    });
  }
  for (const star of stars) {
    const twinkle = .8 + .2 * Math.sin(now * star.speed + star.phase);
    context.fillStyle = `rgba(214,226,244,${star.alpha * twinkle})`;
    context.fillRect(star.x * width, star.y * height, star.radius, star.radius);
  }
  if (now - lastAnalysis >= 1000 / 30 - 1) {
    const analyser = props.analyser;
    let bass = 0;
    let voice = 0;
    let treble = 0;
    if (analyser) {
      if (bins.length !== analyser.frequencyBinCount) bins = new Uint8Array(new ArrayBuffer(analyser.frequencyBinCount));
      analyser.getByteFrequencyData(bins);
      const end = Math.min(bins.length, Math.max(2, Math.ceil(260 * analyser.fftSize / analyser.context.sampleRate)));
      for (let index = 1; index < end; index++) bass += bins[index] / 255;
      bass /= Math.max(1, end - 1);
      const highStart = Math.max(1, Math.floor(2000 * analyser.fftSize / analyser.context.sampleRate));
      const highEnd = Math.min(bins.length, Math.ceil(10000 * analyser.fftSize / analyser.context.sampleRate));
      const voiceEnd = Math.min(bins.length, highStart);
      for (let index = end; index < voiceEnd; index++) voice += bins[index] / 255;
      voice /= Math.max(1, voiceEnd - end);
      for (let index = highStart; index < highEnd; index++) treble += bins[index] / 255;
      treble /= Math.max(1, highEnd - highStart);
    }
    const analysisElapsed = lastAnalysis ? Math.min(100, now - lastAnalysis) : 33;
    lastAnalysis = now;
    const smoothing = 1 - Math.exp(-analysisElapsed / 90);
    bassLevel += (bass - bassLevel) * smoothing;
    highPeak = Math.max(.06, treble, highPeak * Math.exp(-analysisElapsed / 2200));
    const normalizedHigh = treble / highPeak;
    highLevel += (normalizedHigh - highLevel) * smoothing;
    trebleEnergy *= Math.exp(-analysisElapsed / 200);
    trebleAverage += (treble - trebleAverage) * (1 - Math.exp(-analysisElapsed / 650));
    const trebleRise = Math.max(0, treble - previousTreble);
    if (treble > .018 && trebleRise > Math.max(.008, trebleAverage * .09) &&
      treble > trebleAverage * 1.08 && now - lastTrebleBeat > 240) {
      trebleEnergy = Math.min(1, .3 + trebleRise / Math.max(.02, trebleAverage));
      lastTrebleBeat = now;
    }
    previousTreble = treble;
    average += (bass - average) * (1 - Math.exp(-analysisElapsed / 400));
    const bassRise = Math.max(0, bass - previousBass);
    const bassOnset = bassRise > Math.max(.012, average * .07) && bass > average * 1.08;
    voiceLevel += (voice - voiceLevel) * smoothing;
    voiceAverage += (voice - voiceAverage) * (1 - Math.exp(-analysisElapsed / 700));
    const voiceOnset = voice > .07 && voiceLevel - voiceAverage > Math.max(.014, voiceAverage * .10);
    const sustainedVoice = voice > .08 && voiceLevel > .09 && voiceLevel > bass * .65;
    const sinceBeat = now - lastBeat;
    const bassBeat = bass > .065 && bassOnset && sinceBeat > 320;
    const voiceBeat = (voiceOnset && sinceBeat > 450) ||
      (sustainedVoice && sinceBeat > 1120 - Math.min(1, voiceLevel) * 430);
    if (!reducedMotion && (bassBeat || voiceBeat)) {
      lastBeat = now;
      const strength = bassBeat ? Math.min(1, .3 + bass) : Math.min(.76, .43 + voiceLevel * .45);
      waves.push({ born: now, strength, x: 0, z: 13 });
    }
    previousBass = bass;
  }
  if (!reducedMotion) {
    if (drop && now >= drop.landsAt) {
      waves.push({ born: drop.landsAt, strength: .8, x: drop.x, z: drop.z, rain: true });
      drop = undefined;
    }
    if (now >= nextRain) {
      const angle = Math.random() * Math.PI * 2;
      const radius = Math.sqrt(Math.random()) * 11.5;
      drop = { x: Math.cos(angle) * radius, z: 13 + Math.sin(angle) * radius, landsAt: now + fallDuration };
      nextRain = now + minRainInterval + Math.random() * rainIntervalRange;
    }
  }
  waves = waves.filter(wave => now - wave.born < (wave.rain ? 3300 : 5500)).slice(-12);
  const rings = waves.map(wave => {
    const age = (now - wave.born) / 1000;
    return {
      ...wave,
      radius: age * (wave.rain ? 4.8 : 3.7),
      strength: wave.strength * (1 - age / (wave.rain ? 3.3 : 5.5)),
    };
  });
  const compact = width < 700;
  const columns = compact ? 76 : 132;
  const rows = compact ? 73 : 122;
  const spacing = 28 / columns;
  const tileWidth = spacing * .64;
  const heightScale = spacing * .8;
  const baseHeight = heightScale * .35;
  const focal = compact ? height * .7 : Math.min(width, height * 1.65) * .50;
  const cameraHeight = compact ? 7.5 : 6.5;
  const cameraDepth = compact ? 4.5 : 1.3;
  const centerDepth = 200 * .88;
  const centerY = height * .30 + (6.8 - 13 * .21) * focal / (7 + centerDepth);
  const horizonY = centerY - (cameraHeight - 13 * .21) * focal / (cameraDepth + centerDepth);
  const projectedCenterY = horizonY + (cameraHeight - 13 * .41) * focal / (cameraDepth + 13 * .10);
  const cosine = Math.cos(rotation);
  const sine = Math.sin(rotation);
  function rotatePoint(x: number, z: number) {
    const depth = z - 13;
    return { x: x * cosine + depth * sine, z: 13 - x * sine + depth * cosine };
  }
  function project(x: number, z: number, elevation: number) {
    const rotated = rotatePoint(x, z);
    x = rotated.x;
    z = rotated.z;
    const scale = focal / (cameraDepth + z * .90);
    const groundY = horizonY + (cameraHeight - z * .41) * scale;
    const y = projectedCenterY + (groundY - projectedCenterY) * .84 - elevation * scale;
    return { x: width * .5 + x * scale, y, scale };
  }
  function polygon(points: { x: number; y: number }[], color: string) {
    context!.fillStyle = color;
    context!.beginPath();
    points.forEach((point, index) => index ? context!.lineTo(point.x, point.y) : context!.moveTo(point.x, point.y));
    context!.closePath();
    context!.fill();
  }
  // Cache static geometry and noise; only depth changes with camera rotation.
  if (gridColumns !== columns) {
    gridColumns = columns;
    cells = [];
    for (let row = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++) {
        const x = (column - columns / 2) * spacing;
        const z = row * 28 / rows;
        const radius = Math.hypot(x, z - 13);
        if (radius <= 12.5) {
          cells.push({
            x, z, radius, centralWeight: Math.exp(-radius * radius / 12),
            noise: (Math.sin(column * 127.1 + row * 311.7) * 43758.5453) % 1, depth: 0
          });
        }
      }
    }
  }
  // Opaque ground hides stars beneath the circular surface.
  polygon(Array.from({ length: 65 }, (_, index) => {
    const angle = index / 64 * Math.PI * 2;
    return project(Math.cos(angle) * 12.5, 13 + Math.sin(angle) * 12.5, 0);
  }), '#0b0c0d');
  const motion = reducedMotion ? 0 : 1;
  const accelerated = renderer?.draw({
    width, height, focal, cameraHeight, cameraDepth, horizonY, projectedCenterY,
    cosine, sine, tileWidth, heightScale, time: now / 1000, motion,
    treble: (trebleEnergy + highLevel * .12) * motion,
    bass: bassLevel * motion, high: highLevel * motion, palette, rings,
  }, cells, target.width, target.height);
  if (!accelerated) {
    for (const cell of cells) cell.depth = 13 - cell.x * sine + (cell.z - 13) * cosine;
    cells.sort((a, b) => b.depth - a.depth);
    const driftTime = now / 1000;
    for (const { x, z, radius, centralWeight, noise } of cells) {
      const edgeFade = Math.min(1, Math.max(0, (12.5 - radius) / .9));
      let crest = 0;
      let rainCrest = 0;
      for (const ring of rings) {
        const edge = (Math.hypot(x - ring.x, z - ring.z) - ring.radius) / .46;
        if (Math.abs(edge) > 3) continue;
        const response = Math.exp(-edge * edge) * ring.strength;
        crest += response;
        if (ring.rain) rainCrest += response;
      }
      crest = Math.min(1.4, crest);
      const highResponse = reducedMotion ? 0 : (trebleEnergy + highLevel * .12) * centralWeight;
      const surfaceResponse = reducedMotion ? 0 : bassLevel * .10 + highLevel * Math.abs(noise) * .08;
      const beatLift = crest * 1.65 + highResponse * 1.85;
      const idlePhase = driftTime * (1.2 + Math.abs(noise) * 1.7) + noise * Math.PI * 2;
      const idleLift = reducedMotion ? 0 : (1 + Math.sin(idlePhase)) * .32 / (1 + beatLift * 2);
      const lift = Math.min(2.4, beatLift + surfaceResponse + idleLift);
      const elevation = (baseHeight * (1 + Math.abs(noise) * .5) + heightScale * lift) * edgeFade;
      const a = project(x, z, elevation);
      const b = project(x + tileWidth, z, elevation);
      const c = project(x + tileWidth, z + tileWidth, elevation);
      const d = project(x, z + tileWidth, elevation);
      const fade = Math.max(.55, 1 - z / 65) * edgeFade;
      const shade = Math.min(250, Math.round((38 + Math.abs(noise) * 24 + crest * 180 + highResponse * 150 + surfaceResponse * 160) * fade));
      const blend = Math.min(1, .12 + Math.abs(noise) * .22 + crest + highResponse);
      const color = palette[0].map((value, index) =>
        value * (1 - blend) + palette[1][index] * blend);
      const peak = Math.max(40, ...color);
      const whiteMix = Math.min(1, rainCrest * 2.4);
      const topVertices = [a, b, c, d];
      const vertices = topVertices.concat(topVertices.map(point => ({
        ...point,
        y: point.y + elevation * point.scale,
      })));
      for (const { vertices: [i, j, k, l], light } of tileFaces) {
        const first = vertices[i];
        const second = vertices[j];
        const third = vertices[k];
        const area = (second.x - first.x) * (third.y - first.y)
          - (second.y - first.y) * (third.x - first.x);
        if (area >= 0) continue;
        const faceColor = color.map(value => Math.round(
          (value / peak * shade * (1 - whiteMix) + 255 * whiteMix) * light,
        ));
        polygon([first, second, third, vertices[l]], `rgb(${faceColor.join(',')})`);
      }
      if (crest + highResponse > .45) {
        context.fillStyle = `rgba(${palette[1].map(Math.round).join(',')},${Math.min(.16, (crest + highResponse) * .1) * fade})`;
        context.fillRect(a.x - 2, a.y - 2, Math.max(2, b.x - a.x + 4), 4);
      }
    }
  }
  const vignette = foreground.createRadialGradient(width / 2, height * .57, width * .12, width / 2, height * .5, width * .7);
  vignette.addColorStop(0, 'transparent');
  vignette.addColorStop(1, 'rgba(8,9,10,.48)');
  foreground.fillStyle = vignette;
  foreground.fillRect(0, 0, width, height);
  if (drop) {
    const impact = project(drop.x, drop.z, 0);
    const progress = 1 - (drop.landsAt - now) / fallDuration;
    const tipY = -16 + (impact.y + 16) * progress * progress;
    const length = 9 + progress * 19;
    const trail = foreground.createLinearGradient(impact.x, tipY - length, impact.x, tipY);
    trail.addColorStop(0, 'rgba(255,255,255,0)');
    trail.addColorStop(1, 'rgba(255,255,255,.95)');
    foreground.fillStyle = trail;
    foreground.fillRect(impact.x - .75, tipY - length, 1.5, length);
  }
  costSum += performance.now() - started;
  costCount += 1;
  if (fpsLast) {
    fpsSpan += now - fpsLast;
    fpsFrames += 1;
    if (fpsSpan >= 1000) {
      fps.value = Math.round(fpsFrames * 1000 / fpsSpan);
      frameTime.value = Math.round(costSum / costCount);
      fpsSpan = 0;
      fpsFrames = 0;
      costSum = 0;
      costCount = 0;
    }
  }
  fpsLast = now;
}

function restoreRenderer(): void {
  if (surfaceCanvas.value) renderer = createRippleRenderer(surfaceCanvas.value);
}

const loop = useThemeLoop(draw, { isBackground: () => props.backgroundOnly });

onMounted(() => {
  restoreRenderer();
  loop.start();
});
onBeforeUnmount(() => {
  loop.stop();
  renderer?.dispose();
});
</script>

<template>
  <div class="ripple-theme theme-background-surface" @wheel.prevent="onWheel">
    <canvas ref="canvas" class="theme-native-background" aria-hidden="true"></canvas>
    <canvas ref="surfaceCanvas" class="theme-native-background" aria-hidden="true" @webglcontextlost.prevent @webglcontextrestored="restoreRenderer"></canvas>
    <canvas ref="overlayCanvas" class="theme-native-background" aria-hidden="true"></canvas>
    <div v-liquid-glass v-if="!backgroundOnly && fps" class="ripple-fps" :class="{ 'is-low': fps < 24 }" aria-hidden="true">
      {{ fps }} FPS · {{ frameTime }}ms
    </div>
    <div
      v-if="!backgroundOnly && lines.length"
      class="ripple-lyrics"
      :style="{
        '--ripple-lyric-color': lyricColor,
        '--ripple-lyric-accent': lyricAccent,
        '--ripple-lyric-scale': lyricScale,
      }"
    >
      <div
        v-for="slot in visibleLines"
        :key="slot.offset"
        class="ripple-line"
        :class="{
          'is-active': slot.active,
          'is-near': Math.abs(slot.offset) === 1 && Boolean(slot.line),
          'is-empty': !slot.line,
        }"
        :role="slot.line ? 'button' : undefined"
        :tabindex="slot.line ? 0 : undefined"
        @click="slot.line && emit('seek', slot.line.time)"
        @keydown.enter.prevent="slot.line && emit('seek', slot.line.time)"
        @keydown.space.prevent="slot.line && emit('seek', slot.line.time)"
      >
        <span v-if="slot.active && slot.line" :key="slot.line.time" class="lyric-glow-line"><span
          v-for="(item, index) in activeCharacters"
          :key="index"
          class="ripple-char lyric-glow-glyph"
          :style="{ '--lyric-glow-delay': Math.min(index * 55, 2400) + 'ms' }"
          :class="{ 'is-read': item.index < readCount }"
        >{{ item.char }}</span></span>
        <template v-else>{{ slot.line?.text ?? '' }}</template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ripple-theme {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: #0b0c0d;
}

canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}

.ripple-fps {
  display: none;
  position: absolute;
  left: 16px;
  top: calc(env(safe-area-inset-top) + 58px);
  z-index: 2;
  padding: 4px 8px;
  border: 1px solid rgba(255, 255, 255, .08);
  border-radius: 6px;
  background: rgba(8, 10, 12, .42);
  color: rgba(226, 238, 248, .72);
  font: 11px/1 ui-monospace, SFMono-Regular, Menlo, monospace;
  font-variant-numeric: tabular-nums;
  letter-spacing: .02em;
  pointer-events: none;
}

.ripple-fps.is-low {
  border-color: rgba(255, 120, 120, .32);
  color: #ff9f9f;
}

.ripple-lyrics {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  width: min(86%, 64vh + 34vw);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: clamp(3px, .65vh, 8px);
  text-align: center;
  pointer-events: none;
  transform-origin: center;
  animation: ripple-lyric-sway 6.4s ease-in-out infinite;
}

@keyframes ripple-lyric-sway {
  0%, 100% { rotate: 0deg; scale: 1; }
  25% { rotate: -1.15deg; scale: 1.025; }
  50% { rotate: 0deg; scale: .992; }
  75% { rotate: 1.15deg; scale: 1.025; }
}

.ripple-line {
  width: 100%;
  box-sizing: border-box;
  padding: clamp(3px, .7vh, 8px) 14px;
  border-radius: 10px;
  color: var(--ripple-lyric-color, #e6f0f7);
  font-size: calc(clamp(17px, min(2.6vw, 4.25vh), 52px) * var(--ripple-lyric-scale, 1));
  line-height: 1.35;
  opacity: .3;
  text-shadow: 0 2px 14px rgba(0, 0, 0, .6), 0 1px 2px rgba(0, 0, 0, .45);
  pointer-events: auto;
  cursor: pointer;
  user-select: none;
  transition: opacity .45s ease, font-size .2s ease;
}

.ripple-line.is-near { opacity: .5; }

.ripple-line.is-active {
  opacity: 1;
  font-size: calc(clamp(23px, min(3.3vw, 5.5vh), 70px) * var(--ripple-lyric-scale, 1));
  font-weight: 600;
}

.ripple-line.is-empty {
  opacity: 0;
  pointer-events: none;
  cursor: default;
}

.ripple-line:focus-visible {
  outline: 1px solid rgba(255, 255, 255, .35);
  outline-offset: 2px;
}

.ripple-char {
  color: var(--ripple-lyric-color);
  opacity: .55;
  transition: color .18s linear, opacity .18s linear;
}

.ripple-char.is-read {
  color: var(--ripple-lyric-accent);
  opacity: 1;
}

@media (prefers-reduced-motion: reduce) {
  .ripple-lyrics { animation: none; }
  .ripple-line { transition: none; }
}
</style>
