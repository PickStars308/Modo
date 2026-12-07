<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue';
import GlowLyricText from './GlowLyricText.vue';

const props = defineProps<{
  cover?: string;
  title?: string;
  artist?: string;
  playing?: boolean;
  analyser?: AnalyserNode | null;
  lines: { text: string; time: number }[];
  active: number;
  backgroundOnly?: boolean;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const lyricRows = computed(() => [-2, -1, 0, 1, 2].map(offset => ({
  offset, line: props.lines[props.active + offset],
})));
type Stroke = { path: Path2D; length: number; color: string };
type CoverOutline = { width: number; height: number; strokes: Stroke[] };
const art = shallowRef<{ source: string; outline?: CoverOutline; size: string }>();
const outlineCanvas = ref<HTMLCanvasElement | null>(null);
const pulseLayer = ref<HTMLDivElement | null>(null);
const phase = ref<'empty' | 'loading' | 'rendering' | 'ready' | 'error'>('empty');
const phaseText = {
  empty: '等待封面',
  loading: '读取封面',
  rendering: '描边重建',
  ready: '重建完成',
  error: '封面不可用',
} as const;

const contourCases: [number, number][][] = [
  [], [[3, 0]], [[0, 1]], [[3, 1]], [[1, 2]], [[3, 0], [1, 2]], [[0, 2]], [[3, 2]],
  [[2, 3]], [[0, 2]], [[0, 1], [2, 3]], [[1, 2]], [[1, 3]], [[0, 1]], [[3, 0]], [],
];

function traceContours(rgba: Uint8ClampedArray, width: number, height: number): Stroke[] {
  const brightness = new Float32Array(width * height);
  for (let i = 0; i < brightness.length; i += 1) {
    const p = i * 4;
    brightness[i] = (rgba[p] * .2126 + rgba[p + 1] * .7152 + rgba[p + 2] * .0722) * rgba[p + 3] / 255;
  }
  const pointsPerRow = width * 2;
  const strokes: Stroke[] = [];
  for (const [threshold, color] of [[54, '#3d82e3'], [111, '#64bdff'], [166, '#9bdcff'], [212, '#598dff']] as const) {
    const links = new Map<number, Set<number>>();
    for (let y = 0; y < height - 1; y += 1) {
      for (let x = 0; x < width - 1; x += 1) {
        const p = y * width + x;
        const mask = Number(brightness[p] > threshold) | (Number(brightness[p + 1] > threshold) << 1)
          | (Number(brightness[p + width + 1] > threshold) << 2) | (Number(brightness[p + width] > threshold) << 3);
        if (!contourCases[mask].length) continue;
        const top = y * 2 * pointsPerRow + x * 2;
        const edges = [top + 1, top + pointsPerRow + 2, top + pointsPerRow * 2 + 1, top + pointsPerRow];
        for (const [a, b] of contourCases[mask]) {
          const start = edges[a], end = edges[b];
          if (!links.has(start)) links.set(start, new Set());
          if (!links.has(end)) links.set(end, new Set());
          links.get(start)!.add(end);
          links.get(end)!.add(start);
        }
      }
    }
    const starts = [...links.keys()].sort((a, b) => links.get(a)!.size - links.get(b)!.size);
    for (const start of starts) {
      if (!links.get(start)?.size) continue;
      let current = start;
      let x = (start % pointsPerRow) / 2, y = Math.floor(start / pointsPerRow) / 2;
      let length = 0;
      const path = new Path2D();
      path.moveTo(x, y);
      while (links.get(current)?.size) {
        const next = links.get(current)!.values().next().value!;
        links.get(current)!.delete(next);
        links.get(next)!.delete(current);
        const nextX = (next % pointsPerRow) / 2, nextY = Math.floor(next / pointsPerRow) / 2;
        length += Math.hypot(nextX - x, nextY - y);
        path.lineTo(nextX, nextY);
        current = next;
        x = nextX;
        y = nextY;
      }
      if (length >= 4) strokes.push({ path, length, color });
    }
  }
  return strokes.sort((a, b) => b.length - a.length).slice(0, 300);
}

function makeCoverOutline(image: HTMLImageElement): CoverOutline | undefined {
  if (!image.naturalWidth || !image.naturalHeight) return;
  const scale = 210 / Math.max(image.naturalWidth, image.naturalHeight);
  const width = Math.max(1, Math.round(image.naturalWidth * scale));
  const height = Math.max(1, Math.round(image.naturalHeight * scale));
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ink = canvas.getContext('2d', { willReadFrequently: true });
  if (!ink) return;
  ink.drawImage(image, 0, 0, width, height);
  const pixels = ink.getImageData(0, 0, width, height);
  return { width, height, strokes: traceContours(pixels.data, width, height) };
}

watch(outlineCanvas, (canvas, _, onCleanup) => {
  const outline = art.value?.outline;
  const ink = canvas?.getContext('2d');
  if (!outline || !ink || phase.value !== 'rendering') return;
  let start: number | undefined;
  let frame = 0;
  const draw = (now: number) => {
    start ??= now;
    const elapsed = now - start;
    ink.clearRect(0, 0, outline.width, outline.height);
    ink.lineCap = 'round';
    ink.lineJoin = 'round';
    ink.lineWidth = .72;
    for (let i = 0; i < outline.strokes.length; i += 1) {
      const stroke = outline.strokes[i];
      const delay = i / outline.strokes.length * 620;
      const progress = Math.min(1, Math.max(0, (elapsed - delay) / 1000));
      if (!progress) continue;
      ink.strokeStyle = stroke.color;
      ink.setLineDash(progress === 1 ? [] : [stroke.length * progress, stroke.length + 1]);
      ink.stroke(stroke.path);
    }
    if (elapsed < 1640) frame = requestAnimationFrame(draw);
  };
  frame = requestAnimationFrame(draw);
  onCleanup(() => cancelAnimationFrame(frame));
}, { flush: 'post' });

function heartbeat(age: number): number {
  const beat = (elapsed: number, decay: number) => elapsed >= 0
    ? (1 - Math.exp(-elapsed / 15)) * Math.exp(-elapsed / decay) : 0;
  return beat(age, 62) + beat(age - 142, 60) * .48;
}

watch([pulseLayer, () => props.playing, () => props.analyser], ([layer, playing, analyser], _, onCleanup) => {
  if (!layer || !playing || !analyser) return;
  const motion = window.matchMedia('(prefers-reduced-motion: reduce)');
  const spectrum = new Uint8Array(analyser.frequencyBinCount);
  const binHz = analyser.context.sampleRate / analyser.fftSize;
  const first = Math.max(1, Math.ceil(43 / binHz));
  const end = Math.min(spectrum.length, Math.max(first + 1, Math.ceil(155 / binHz)));
  let frame = 0, lastTime = 0, average = .12, previous = 0, lastBeat = -Infinity;
  function draw(now: number): void {
    frame = 0;
    if (!layer || !analyser || motion.matches || document.hidden) return;
    const dt = lastTime ? Math.min(50, now - lastTime) : 16;
    lastTime = now;
    analyser.getByteFrequencyData(spectrum);
    let bass = 0;
    for (let bin = first; bin < end; bin += 1) bass += spectrum[bin];
    const energy = bass / Math.max(1, (end - first) * 255);
    if (energy > Math.max(.16, average + .047) && energy > previous + .013 && now - lastBeat > 245) lastBeat = now;
    average += (energy - average) * (1 - Math.exp(-dt / 370));
    previous = energy;
    const pulse = heartbeat(now - lastBeat);
    layer.style.setProperty('--cover-pulse', (1 + pulse * .102).toFixed(4));
    frame = requestAnimationFrame(draw);
  }
  function sync(): void {
    cancelAnimationFrame(frame);
    frame = 0;
    lastTime = 0;
    lastBeat = -Infinity;
    if (!motion.matches && !document.hidden) frame = requestAnimationFrame(draw);
    else layer?.style.removeProperty('--cover-pulse');
  }
  motion.addEventListener('change', sync);
  document.addEventListener('visibilitychange', sync);
  sync();
  onCleanup(() => {
    cancelAnimationFrame(frame);
    motion.removeEventListener('change', sync);
    document.removeEventListener('visibilitychange', sync);
    layer.style.removeProperty('--cover-pulse');
  });
}, { flush: 'post' });
function finishRender(): void {
  if (phase.value === 'rendering') phase.value = 'ready';
}

watch(() => props.cover, (source, _, onCleanup) => {
  art.value = undefined;
  phase.value = source ? 'loading' : 'empty';
  if (!source) return;
  const image = new Image();
  image.onload = () => {
    let outline: CoverOutline | undefined;
    try { outline = makeCoverOutline(image); } catch { /* Pixel access may be unavailable for remote artwork. */ }
    art.value = { source, outline, size: `${image.naturalWidth} × ${image.naturalHeight}` };
    phase.value = window.matchMedia('(prefers-reduced-motion: reduce)').matches ? 'ready' : 'rendering';
  };
  image.onerror = () => { phase.value = 'error'; };
  onCleanup(() => { image.onload = null; image.onerror = null; });
  image.src = source;
}, { immediate: true });
</script>

<template>
  <div class="theme-background-surface neon-terminal absolute inset-0 overflow-hidden text-[#d8faff]">
    <div v-if="!backgroundOnly" class="relative z-1 grid h-full grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
      <section class="terminal-panel relative grid min-w-0 grid-rows-[minmax(0,1fr)_auto] gap-3 px-[clamp(14px,6vw,94px)] pt-[clamp(30px,9vh,74px)] pb-[clamp(12px,6vh,60px)]">
        <div class="grid min-h-0 content-center gap-[clamp(4px,1.3vh,14px)]">
          <div v-for="row in lyricRows" :key="row.offset" class="min-h-[1em] min-w-0">
            <template v-if="row.line">
              <p v-if="row.offset === 0" role="button" tabindex="0" :data-lyric-seek="row.line.time"
                class="m-0 line-clamp-3 text-[clamp(19px,min(3.65vw,7vh),52px)] font-650 leading-tight [overflow-wrap:anywhere]">
                <GlowLyricText :text="row.line.text" />
              </p>
              <button v-else type="button"
                class="block w-full truncate border-0 bg-transparent p-0 text-left text-[clamp(11px,min(1.8vw,4vh),23px)] cursor-pointer hover:text-white"
                :class="Math.abs(row.offset) === 1 ? 'text-[#a8bccb]' : 'text-[#788699]'"
                :title="row.line.text" @click="emit('seek', row.line.time)">{{ row.line.text }}</button>
            </template>
          </div>
        </div>
        <aside aria-label="终端日志"
          class="terminal-log relative grid min-w-0 gap-2 font-mono text-[clamp(9px,1.2vw,14px)]">
          <div class="terminal-meter h-px" aria-hidden="true">
            <span v-if="art" :key="art.source" :class="{ 'is-rendering': phase === 'rendering' }"></span>
          </div>
          <div class="flex flex-wrap gap-x-4 text-[#70f9ed]">
            <span>COVER / {{ phaseText[phase] }}</span>
            <span v-if="art" class="text-[#89a7ba]">{{ art.size }}</span>
          </div>
          <p class="m-0 truncate text-[#fd8be0]" :title="[title, artist].filter(Boolean).join(' · ')">
            AUDIO / {{ title ? (playing ? '播放中' : '已暂停') : '未播放' }}
            <template v-if="title"> · {{ title }}</template><template v-if="artist"> · {{ artist }}</template>
          </p>
        </aside>
      </section>
      <div class="cover-wall relative min-w-0 overflow-hidden bg-[#090e1c]" role="img" aria-label="专辑封面">
        <div v-if="art" :key="art.source" ref="pulseLayer" class="cover-pulse-layer absolute inset-0"
          :class="{ 'is-rendering': phase === 'rendering' }">
          <div class="cover-solid cover-image absolute inset-0" :style="{ backgroundImage: `url(${JSON.stringify(art.source)})` }"
            @animationend.self="finishRender"></div>
          <canvas v-if="art.outline && phase === 'rendering'" ref="outlineCanvas" class="cover-outline absolute right-0 top-0 h-full w-auto max-w-none"
            :width="art.outline.width" :height="art.outline.height" aria-hidden="true" />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.neon-terminal {
  background:
    repeating-linear-gradient(90deg, #64f8f108 0 1px, transparent 1px 52px),
    repeating-linear-gradient(0deg, #64f8f108 0 1px, transparent 1px 52px),
    radial-gradient(ellipse at 77% 50%, #17263f, #0e1122 54%, #080b15 87%);
}
.terminal-panel::before {
  position: absolute;
  inset: 14% 5% 10%;
  border-left: 1px solid #55e1e538;
  border-top: 1px solid #55e1e526;
  pointer-events: none;
  content: '';
}
.cover-wall { box-shadow: -1px 0 #55e1e56b, -8px 0 24px #1acbde1c; }
.cover-pulse-layer { transform-origin: right center; transform: scale(var(--cover-pulse, 1)); }
.cover-image {
  background-size: auto 100%; background-position: right center; background-repeat: no-repeat;
  filter: grayscale(1) sepia(1) saturate(2.65) hue-rotate(166deg) brightness(.84) contrast(1.14);
}
.cover-solid::after {
  position: absolute;
  inset: 0;
  content: '';
  pointer-events: none;
  opacity: .58;
  mix-blend-mode: soft-light;
  background:
    repeating-linear-gradient(0deg, #120e1a78 0 1px, #eff7ff35 1px 2px, transparent 2px 4px),
    repeating-linear-gradient(90deg, #120e1a81 0 1px, #fff4d94d 1px 2px, transparent 2px 5px),
    repeating-linear-gradient(34deg, transparent 0 7px, #ffffff25 7px 8px, transparent 8px 13px);
}
.is-rendering .cover-solid { animation: terminal-materialize 2.35s ease-out both; }
.cover-outline { filter: drop-shadow(0 0 4px #418dff); animation: terminal-outline 2.35s linear both; }
.terminal-meter { background: #72f5ee29; }
.terminal-meter span { display: block; height: 100%; background: linear-gradient(90deg, #50ffe4, #ff66dc); }
.terminal-meter .is-rendering { transform-origin: left; animation: terminal-meter 2.35s ease-out both; }
@keyframes terminal-materialize {
  0%, 61% { opacity: 0; }
  100% { opacity: 1; }
}
@keyframes terminal-outline {
  0%, 65% { opacity: 1; }
  100% { opacity: 0; }
}
@keyframes terminal-meter { from { transform: scaleX(0); } to { transform: scaleX(1); } }
@media (prefers-reduced-motion: reduce) {
  .is-rendering .cover-solid, .cover-outline,
  .terminal-meter .is-rendering { animation-duration: 1ms; }
}
</style>
