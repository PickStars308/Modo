<script setup lang="ts">
import GlowLyricText from './GlowLyricText.vue';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

interface Line { text: string; time: number }
const props = defineProps<{
  backgroundOnly?: boolean;
  math?: boolean;
  followVertical?: boolean;
  lines: Line[];
  active: number;
  time?: number;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number]; cameraLift: [offset: number] }>();

const spacing = 520;
const perspective = 650;
const scene = ref<HTMLElement | null>(null);
const canvas = ref<HTMLCanvasElement | null>(null);
const camera = ref(0);
const cameraLift = ref(0);
const viewport = ref({ width: 0, height: 0 });
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

const lyricPositions = computed(() => {
  const positions: { x: number; y: number }[] = [];
  props.lines.forEach((line, index) => {
    let hash = 2166136261 ^ index;
    for (let offset = 0; offset < line.text.length; offset++) {
      hash = Math.imul(hash ^ line.text.charCodeAt(offset), 16777619);
    }
    let x = ((hash >>> 0) % 997) / 996 - .5;
    let y = ((Math.imul(hash ^ (hash >>> 16), 2246822519) >>> 0) % 991) / 990 - .5;
    const previous = positions[index - 1];
    if (previous && Math.hypot(x - previous.x, y - previous.y) < .24) {
      x += x < 0 ? .5 : -.5;
      y += y < 0 ? .3 : -.3;
    }
    positions.push({ x, y });
  });
  return positions;
});

const viewOffset = computed(() => {
  const position = camera.value / spacing;
  const index = Math.floor(position);
  const current = lyricPositions.value[index];
  if (!current || reducedMotion.matches) return { x: 0, y: 0 };
  const next = lyricPositions.value[index + 1] ?? current;
  const blend = (position - index) ** 2;
  return {
    x: (current.x + (next.x - current.x) * blend) * viewport.value.width * .18,
    y: (current.y + (next.y - current.y) * blend) * viewport.value.height * .14,
  };
});

const target = computed(() => {
  const index = Math.max(0, props.active);
  const current = props.lines[index];
  const next = props.lines[index + 1];
  const duration = next && current ? next.time - current.time : 0;
  const progress = current && duration > 0
    ? Math.max(0, Math.min(1, ((props.time ?? current.time) - current.time) / duration))
    : 0;
  return (index + progress * .58) * spacing;
});

const visible = computed(() => {
  if (reducedMotion.matches) {
    const line = props.lines[props.active];
    return line ? [{ line, index: props.active, x: 0, y: 0, z: 0, opacity: 1 }] : [];
  }
  const first = Math.max(0, Math.floor(camera.value / spacing) - 1);
  return props.lines.slice(first, first + 7).flatMap((line, offset) => {
    const index = first + offset;
    const z = camera.value - index * spacing;
    if (z > 540) return [];
    const opacity = z > 200 ? Math.max(0, 1 - (z - 200) / 340)
      : Math.max(.08, 1 + Math.min(0, z) / 2300);
    const position = lyricPositions.value[index];
    return [{
      line, index, z, opacity,
      x: props.followVertical ? 0 : position.x * viewport.value.width * .43 - viewOffset.value.x,
      y: props.followVertical
        ? (verticalPosition(index) - cameraLift.value) * viewport.value.height
        : position.y * viewport.value.height * .52 - viewOffset.value.y,
    }];
  });
});

function verticalPosition(index: number): number {
  return (lyricPositions.value[index]?.y ?? 0) * .38;
}

type Point = [number, number, number];
const cubeFaces = [
  { axis: 0, side: -1, light: .65 }, { axis: 0, side: 1, light: .65 },
  { axis: 1, side: -1, light: 1 }, { axis: 1, side: 1, light: .5 },
  { axis: 2, side: -1, light: .83 }, { axis: 2, side: 1, light: .83 },
].map(face => ({
  ...face,
  dots: Array.from({ length: 144 }, (_, index): Point => {
    const point: Point = [0, 0, 0];
    point[face.axis] = face.side;
    point[(face.axis + 1) % 3] = (index % 12 + .5) / 6 - 1;
    point[(face.axis + 2) % 3] = (Math.floor(index / 12) + .5) / 6 - 1;
    return point;
  }),
}));
const cylinder: Point[] = [];
for (let ring = 0; ring <= 12; ring++) {
  for (let dot = 0; dot < 32; dot++) {
    const angle = dot / 32 * Math.PI * 2;
    cylinder.push([Math.cos(angle) * .75, ring / 6 - 1, Math.sin(angle) * .75]);
    if (ring < 5) {
      for (const side of [-1, 1]) cylinder.push([Math.cos(angle) * .15 * ring, side, Math.sin(angle) * .15 * ring]);
    }
  }
}
const vertices: Point[] = [[0, -1, 0], [-.95, .8, -.6], [.95, .8, -.6], [0, .8, 1]];
const pyramid: Point[] = [];
for (const [a, b, c] of [[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 2, 3]]) {
  for (let row = 0; row <= 12; row++) {
    for (let column = 0; column <= 12 - row; column++) {
      pyramid.push(vertices[a].map((value, axis) =>
        (value * (12 - row - column) + vertices[b][axis] * row + vertices[c][axis] * column) / 12) as Point);
    }
  }
}
const shapes = [cubeFaces.flatMap(face => face.dots), cylinder, pyramid];
const sparseShapes = shapes.map(shape => shape.filter((_, index) => index % 3 === 0));
const objectCount = 18;
const bearingStart = Math.random() * Math.PI * 2;
const objects = Array.from({ length: objectCount }, (_, index) => {
  const bearing = bearingStart + index * Math.PI * (3 - Math.sqrt(5)) + (Math.random() - .5) * .5;
  const distance = .58 + Math.random() * .94;
  const small = index >= 10;
  return {
    x: Math.cos(bearing) * distance,
    y: Math.sin(bearing) * distance,
    size: small ? 15 + Math.random() * 18 : 22 + Math.random() * 37,
    depth: ((index * 7 % objectCount) + Math.random()) / objectCount * 4590,
    angle: Math.random() * Math.PI * 2,
    pitch: (Math.random() - .5) * 2.3,
    roll: (Math.random() - .5) * 2.6,
    speed: .00012 + Math.random() * .00024,
    glitter: 2100 + Math.random() * 5100,
    dots: (small ? sparseShapes : shapes)[index % shapes.length],
    index,
  };
});

const defaultColors: Point[] = [[167, 203, 255], [137, 225, 238], [201, 158, 244], [246, 168, 170]];
let colors = defaultColors;
let objectColors: Point[] = [];
function rebuildObjectColors(): void {
  objectColors = objects.map(object => {
    const color = colors[object.index % colors.length];
    const lift = .22 + Math.min(3, Math.floor(object.index / colors.length)) * .05;
    return color.map(channel => Math.round(channel + (255 - channel) * Math.min(.85, lift))) as Point;
  });
}
rebuildObjectColors();
watch(() => props.cover, (source, _, cleanup) => {
  colors = defaultColors;
  if (!source || props.math) return;
  const cover = new Image();
  cover.crossOrigin = 'anonymous';
  cleanup(() => { cover.onload = null; });
  cover.onload = () => {
    const sample = document.createElement('canvas');
    sample.width = sample.height = 32;
    const context = sample.getContext('2d', { willReadFrequently: true });
    if (!context) return;
    try {
      context.drawImage(cover, 0, 0, 32, 32);
      const data = context.getImageData(0, 0, 32, 32).data;
      const buckets = new Map<number, { color: Point; count: number }>();
      for (let i = 0; i < data.length; i += 4) {
        const pixel: Point = [data[i], data[i + 1], data[i + 2]];
        if (data[i + 3] < 128 || Math.max(...pixel) < 35) continue;
        const key = (pixel[0] >> 5) * 64 + (pixel[1] >> 5) * 8 + (pixel[2] >> 5);
        const bucket = buckets.get(key);
        if (bucket) bucket.count++;
        else buckets.set(key, { color: pixel, count: 1 });
      }
      const palette: Point[] = [];
      for (const { color } of [...buckets.values()].sort((a, b) => b.count - a.count)) {
        if (palette.every(other => Math.hypot(...color.map((channel, i) => channel - other[i])) > 48)) palette.push(color);
        if (palette.length === objects.length) break;
      }
      if (palette.length) { colors = palette; rebuildObjectColors(); }
    } catch { /* Cross-origin images can prevent pixel sampling. */ }
  };
  cover.src = source;
}, { immediate: true });
let previous = 0;
let context: CanvasRenderingContext2D | null = null;

function draw(now: number): void {
  if (document.hidden) {
    previous = 0;
    return;
  }
  const elapsed = previous ? Math.min(50, now - previous) : 16;
  previous = now;
  const distance = target.value - camera.value;
  if (reducedMotion.matches || Math.abs(distance) > spacing * 3) camera.value = target.value;
  else if (Math.abs(distance) > .1) camera.value += distance * (1 - Math.exp(-elapsed / 185));
  if (props.followVertical) {
    const lift = reducedMotion.matches ? 0 : verticalPosition(props.active);
    const difference = lift - cameraLift.value;
    const next = Math.abs(difference) < .001 ? lift : cameraLift.value + difference * (1 - Math.exp(-elapsed / 360));
    if (next !== cameraLift.value) {
      cameraLift.value = next;
      emit('cameraLift', next);
    }
  }

  if (!scene.value) return;
  const { clientWidth: width, clientHeight: height } = scene.value;
  if (!width || !height) return;
  if (width !== viewport.value.width || height !== viewport.value.height) {
    viewport.value = { width, height };
  }
  const element = canvas.value;
  if (!element || !context) return;
  const ratio = themePixelRatio(width, height, isMobile);
  const pixelWidth = Math.round(width * ratio);
  const pixelHeight = Math.round(height * ratio);
  if (element.width !== pixelWidth || element.height !== pixelHeight) {
    element.width = pixelWidth;
    element.height = pixelHeight;
  }
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  const travel = reducedMotion.matches ? 0 : camera.value;
  const offset = viewOffset.value;
  const lane = Math.min(width * .8, 840);
  for (const object of objects) {
    const depth = ((object.depth - travel) % 4590 + 4590) % 4590 - 390;
    const angle = object.angle + (reducedMotion.matches ? 0 : now * object.speed);
    const cosine = Math.cos(angle);
    const sine = Math.sin(angle);
    const pitchCosine = Math.cos(object.pitch), pitchSine = Math.sin(object.pitch);
    const rollCosine = Math.cos(object.roll), rollSine = Math.sin(object.roll);
    const fade = Math.min(1, (depth + 390) / 200, (4200 - depth) / 550);
    if (fade <= 0) continue;
    const centerX = object.x * lane - offset.x;
    const centerY = object.y * height - offset.y;
    const projectedScale = perspective / (perspective + depth);
    const margin = object.size * projectedScale * 2.5;
    if (Math.abs(centerX * projectedScale) > width / 2 + margin ||
        Math.abs(centerY * projectedScale) > height / 2 + margin) continue;
    const flashPhase = ((now + object.depth) % object.glitter) / object.glitter;
    const flash = reducedMotion.matches ? 0 : Math.max(0, 1 - Math.abs(flashPhase - .5) * 17) ** 2;
    const baseColor = objectColors[object.index];
    const flashMix = flash * .45;
    const r = Math.round(baseColor[0] + (255 - baseColor[0]) * flashMix);
    const g = Math.round(baseColor[1] + (255 - baseColor[1]) * flashMix);
    const b = Math.round(baseColor[2] + (255 - baseColor[2]) * flashMix);
    context.fillStyle = `rgba(${r},${g},${b},${fade * (.36 + flash * .55)})`;
    context.beginPath();
    for (const [x, y, z] of object.dots) {
      const horizontal = x * cosine + z * sine;
      const yawDepth = z * cosine - x * sine;
      const vertical = y * pitchCosine - yawDepth * pitchSine;
      const pointZ = depth + (y * pitchSine + yawDepth * pitchCosine) * object.size;
      const pointX = centerX + (horizontal * rollCosine - vertical * rollSine) * object.size;
      const pointY = centerY + (horizontal * rollSine + vertical * rollCosine) * object.size;
      const scale = perspective / (perspective + pointZ);
      const dotSize = Math.max(.55, object.size * scale * .105);
      context.rect(width / 2 + pointX * scale - dotSize / 2,
        height / 2 + pointY * scale - dotSize / 2, dotSize, dotSize);
    }
    context.fill();
  }
}
watch(() => props.lines, () => { camera.value = target.value; });
const loop = useThemeLoop(draw, { isBackground: () => props.backgroundOnly });

onMounted(() => {
  camera.value = target.value;
  context = canvas.value?.getContext('2d') ?? null;
  loop.start();
});
onBeforeUnmount(() => loop.stop());
</script>

<template>
  <div ref="scene" class="flight-theme theme-background-surface" :class="{ 'math-theme': math }">
    <canvas v-if="!$slots.default" ref="canvas" class="theme-native-background" aria-hidden="true"></canvas>
    <slot />
    <div v-if="!backgroundOnly" class="flight-scene" :class="{ 'centered-lyrics': followVertical }" :style="{ perspective: perspective + 'px' }">
      <div
        v-for="{ line, index, x, y, z, opacity } in visible"
        :key="index"
        role="button"
        tabindex="0"
        class="flight-line"
        :class="{ current: index === active }"
        :aria-current="index === active ? 'true' : undefined"
        :style="{ transform: `translate(-50%, -50%) translate3d(${x}px, ${y}px, ${z}px)`, opacity }"
        @click="emit('seek', line.time)"
        @keydown.enter.prevent="emit('seek', line.time)"
      >
        <GlowLyricText v-if="index === active" :text="line.text || '♪'" />
        <template v-else>{{ line.text || '♪' }}</template>
      </div>
    </div>
  </div>
</template>

<style scoped>
.flight-theme {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  background: radial-gradient(ellipse at 50% 48%, #131b2d 0%, #0b0e18 45%, #08090d 78%);
}
canvas, .flight-scene { position: absolute; inset: 0; width: 100%; height: 100%; }
canvas { pointer-events: none; }
.math-theme {
  background: radial-gradient(ellipse at 50% 48%, #122724 0%, #0b171b 50%, #070e13 85%);
}
.flight-line {
  position: absolute;
  left: 50%;
  top: 44%;
  width: max-content;
  max-width: min(80%, 900px);
  padding: 0;
  border: 0;
  background: transparent;
  color: #a4b3c9;
  font-size: clamp(17px, 3.1vw, 43px);
  line-height: 1.32;
  overflow-wrap: anywhere;
  text-wrap: balance;
  text-shadow: 0 5px 24px #080b14;
  cursor: pointer;
}
.flight-line.current {
  color: #f0f5ff;
  font-weight: 650;
}
.centered-lyrics .flight-line { top: 50%; text-align: center; }
.flight-line:focus-visible { outline: 1px solid #c5d6ff; outline-offset: 6px; }
</style>
