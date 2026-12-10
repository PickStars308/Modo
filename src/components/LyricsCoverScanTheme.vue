<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import GlowLyricText from './GlowLyricText.vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio } from '../lib/themeAnimation';
import {
  COVER_PERSPECTIVE, COVER_RENDER_SCALE, createCoverParticleFallback, createCoverParticleRenderer, sampleCoverParticles,
  type CoverParticleRenderer, type ParticlePose,
} from '../lib/coverParticles';

const props = defineProps<{
  cover?: string;
  lines: { text: string; time: number }[];
  active: number;
  playing?: boolean;
  backgroundOnly?: boolean;
  analyser?: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();

const viewport = ref<HTMLDivElement | null>(null);
const gpuCanvas = ref<HTMLCanvasElement | null>(null);
const fallbackCanvas = ref<HTMLCanvasElement | null>(null);
const lyricPlane = ref<HTMLDivElement | null>(null);
const useGpu = ref(false);
const lines = computed(() => {
  const first = Math.max(0, props.active - 2);
  return props.lines.slice(first, props.active + 3).map((line, offset) => ({
    ...line,
    index: first + offset,
    position: first + offset - props.active,
    depthLevel: Math.abs(first + offset - props.active),
  }));
});

const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const pose: ParticlePose = { pitch: 0, yaw: 0, phase: 0, amplitude: 0 };
const target = { pitch: 0, yaw: 0 };
const turn = Math.PI * 2;
let drag: { id: number; x: number; y: number; pitch: number; yaw: number; radiansPerPixel: number; moved: boolean } | undefined;
let suppressClick = false;
let seekTimer: number | undefined;
const doubleClickDelay = 500;
let points: Float32Array | undefined;
let gpu: CoverParticleRenderer | undefined;
let fallback: CoverParticleRenderer | undefined;
let spectrum = new Uint8Array(0);
let observer: ResizeObserver | undefined;
let frame = 0;
let lastPaint = 0;
let sceneWidth = 0;

function queueDraw(): void {
  if (!frame && viewport.value) frame = requestAnimationFrame(draw);
}

function bassLevel(analyser: AnalyserNode): number {
  if (spectrum.length !== analyser.frequencyBinCount) spectrum = new Uint8Array(analyser.frequencyBinCount);
  analyser.getByteFrequencyData(spectrum);
  const hzPerBin = analyser.context.sampleRate / analyser.fftSize;
  const first = Math.max(1, Math.ceil(45 / hzPerBin));
  const end = Math.min(spectrum.length, Math.max(first + 1, Math.ceil(190 / hzPerBin)));
  let bass = 0;
  for (let bin = first; bin < end; bin += 1) bass += spectrum[bin];
  return bass / Math.max(1, (end - first) * 255);
}

function projectLyrics(): void {
  const element = lyricPlane.value;
  if (!element || !sceneWidth) return;
  const distance = sceneWidth / (2 * COVER_PERSPECTIVE);
  // CSS points Y down; the particle renderer points Y up.
  const transform = `perspective(${distance}px) rotateX(${-pose.pitch}rad) rotateY(${pose.yaw}rad)`;
  if (element.style.transform !== transform) element.style.transform = transform;
  const width = `${sceneWidth}px`;
  if (element.style.getPropertyValue('--lyric-scene-width') !== width) {
    element.style.setProperty('--lyric-scene-width', width);
    element.style.setProperty('--lyric-camera-factor', String(2 * COVER_PERSPECTIVE));
  }
  const layer = Math.cos(pose.pitch) * Math.cos(pose.yaw) >= 0 ? '2' : '0';
  if (element.style.zIndex !== layer) element.style.zIndex = layer;
}

function draw(now: number): void {
  frame = 0;
  const renderer = gpu ?? fallback;
  if (!renderer) return;
  if (!gpu && lastPaint && now - lastPaint < 31) {
    queueDraw();
    return;
  }
  const dt = lastPaint ? Math.min(.05, (now - lastPaint) / 1000) : 1 / 60;
  lastPaint = now;
  const ease = reducedMotion.matches ? 1 : 1 - Math.exp(-dt * 15);
  pose.pitch += (target.pitch - pose.pitch) * ease;
  pose.yaw += (target.yaw - pose.yaw) * ease;
  if (Math.abs(target.pitch - pose.pitch) < .001) pose.pitch = target.pitch;
  if (Math.abs(target.yaw - pose.yaw) < .001) pose.yaw = target.yaw;

  const analyser = points && props.playing && !props.backgroundOnly && !reducedMotion.matches ? props.analyser : null;
  const bass = analyser ? bassLevel(analyser) : 0;
  pose.amplitude += (bass * .09 - pose.amplitude) * ease;
  if (!analyser && pose.amplitude < .001) pose.amplitude = 0;
  if (analyser) pose.phase += dt * (2.8 + bass * 3.4);

  renderer.draw(pose);
  projectLyrics();
  if (analyser || pose.amplitude || pose.pitch !== target.pitch || pose.yaw !== target.yaw) queueDraw();
  else lastPaint = 0;
}

function resize(): void {
  const width = viewport.value?.clientWidth;
  if (!width) return;
  sceneWidth = width;
  const pixels = Math.round(width * COVER_RENDER_SCALE * themePixelRatio(width, width, isMobile));
  for (const canvas of [gpuCanvas.value, fallbackCanvas.value]) {
    if (canvas && canvas.width !== pixels) canvas.width = canvas.height = pixels;
  }
  queueDraw();
}

function configureRenderer(): void {
  gpu?.dispose();
  gpu = gpuCanvas.value ? createCoverParticleRenderer(gpuCanvas.value) : undefined;
  useGpu.value = Boolean(gpu);
  if (!gpu && !fallback && fallbackCanvas.value) fallback = createCoverParticleFallback(fallbackCanvas.value);
  (gpu ?? fallback)?.upload(points);
  resize();
}

function onContextLost(event: Event): void {
  event.preventDefault();
  gpu = undefined;
  useGpu.value = false;
  if (!fallback && fallbackCanvas.value) fallback = createCoverParticleFallback(fallbackCanvas.value);
  fallback?.upload(points);
  queueDraw();
}

function setAngle(pitch: number, yaw: number): void {
  target.pitch = pitch;
  target.yaw = yaw;
  queueDraw();
}

function startDrag(event: PointerEvent): void {
  if (props.backgroundOnly || !event.isPrimary || event.button !== 0 || drag) return;
  suppressClick = false;
  drag = {
    id: event.pointerId, x: event.clientX, y: event.clientY, pitch: target.pitch, yaw: target.yaw,
    radiansPerPixel: turn / Math.max(235, sceneWidth), moved: false,
  };
}

function moveDrag(event: PointerEvent): void {
  if (drag?.id !== event.pointerId) return;
  const dx = event.clientX - drag.x;
  const dy = event.clientY - drag.y;
  if (!drag.moved) {
    const threshold = event.pointerType === 'touch' ? 8 : 5;
    if (Math.hypot(dx, dy) < threshold) return;
    drag.moved = true;
    suppressClick = true;
    window.clearTimeout(seekTimer);
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  }
  setAngle(
    drag.pitch - dy * drag.radiansPerPixel,
    drag.yaw + dx * drag.radiansPerPixel,
  );
}

function endDrag(event: PointerEvent): void {
  if (drag?.id === event.pointerId) drag = undefined;
}

function leaveBeforeDrag(event: PointerEvent): void {
  if (!drag?.moved) endDrag(event);
}

function clickLyric(event: MouseEvent): void {
  if (props.backgroundOnly || !(event.target instanceof Element)) return;
  if (event.detail > 1) {
    window.clearTimeout(seekTimer);
    return;
  }
  if (suppressClick && event.detail > 0) return;
  const lyric = event.target.closest<HTMLElement>('[data-cover-lyric-time]');
  const time = Number(lyric?.dataset.coverLyricTime);
  if (!Number.isFinite(time)) return;
  window.clearTimeout(seekTimer);
  // Keyboard activation is immediate. A pointer click waits for a double-click
  // so resetting the camera cannot also restart the selected lyric.
  if (event.detail === 0) emit('seek', time);
  else seekTimer = window.setTimeout(() => {
    if (!props.backgroundOnly) emit('seek', time);
  }, doubleClickDelay);
}

function doubleClickScene(): void {
  window.clearTimeout(seekTimer);
  if (!suppressClick) resetView();
}

function resetView(): void {
  if (props.backgroundOnly) return;
  setAngle(Math.round(pose.pitch / turn) * turn, Math.round(pose.yaw / turn) * turn);
}

function onKeyTilt(event: KeyboardEvent): void {
  switch (event.key) {
    case 'ArrowUp': setAngle(target.pitch + .1, target.yaw); break;
    case 'ArrowDown': setAngle(target.pitch - .1, target.yaw); break;
    case 'ArrowLeft': setAngle(target.pitch, target.yaw - .1); break;
    case 'ArrowRight': setAngle(target.pitch, target.yaw + .1); break;
    case 'Home': resetView(); break;
    default: return;
  }
  event.preventDefault();
}

watch(() => props.cover, (cover, _, onCleanup) => {
  points = undefined;
  (gpu ?? fallback)?.upload(points);
  queueDraw();
  if (!cover) return;
  const image = new Image();
  image.onload = () => {
    try {
      points = sampleCoverParticles(image);
    } catch {
      points = undefined;
    }
    (gpu ?? fallback)?.upload(points);
    queueDraw();
  };
  onCleanup(() => { image.onload = null; });
  image.src = cover;
}, { immediate: true });
watch(() => [props.playing, props.analyser, props.backgroundOnly], queueDraw);
watch(() => props.backgroundOnly, backgroundOnly => {
  if (!backgroundOnly) return;
  window.clearTimeout(seekTimer);
  drag = undefined;
});

onMounted(() => {
  configureRenderer();
  if (!viewport.value) return;
  observer = new ResizeObserver(resize);
  observer.observe(viewport.value);
  reducedMotion.addEventListener('change', queueDraw);
});

onBeforeUnmount(() => {
  window.clearTimeout(seekTimer);
  observer?.disconnect();
  reducedMotion.removeEventListener('change', queueDraw);
  cancelAnimationFrame(frame);
  gpu?.dispose();
  fallback?.dispose();
});
</script>

<template>
  <div class="theme-background-surface cover-scan" :class="{ 'is-interactive': !backgroundOnly }"
    role="group" aria-label="封面与歌词，拖拽旋转，双击复位" :tabindex="backgroundOnly ? -1 : 0"
    @pointerdown="startDrag" @pointermove="moveDrag" @pointerup="endDrag" @pointerleave="leaveBeforeDrag"
    @pointercancel="endDrag" @lostpointercapture.self="endDrag" @click.stop="clickLyric"
    @dblclick.stop="doubleClickScene" @keydown="onKeyTilt">
    <div ref="viewport" class="cover-scene" :style="{ '--cover-render-size': `${COVER_RENDER_SCALE * 100}%` }">
      <div class="cover-particles">
        <canvas v-show="useGpu" ref="gpuCanvas" aria-hidden="true"
          @webglcontextlost="onContextLost" @webglcontextrestored="configureRenderer" />
        <canvas v-show="!useGpu" ref="fallbackCanvas" aria-hidden="true" />
      </div>
      <div v-if="!backgroundOnly" ref="lyricPlane" class="cover-lyrics">
        <TransitionGroup name="cover-line">
          <p v-for="line in lines" :key="`${line.index}:${line.time}:${line.text}`"
            :class="{ 'is-current': line.position === 0 }"
            :style="{ '--line-offset': line.position, '--depth-level': line.depthLevel }">
            <span class="lyric-text pointer-events-auto" role="button" tabindex="0" :data-cover-lyric-time="line.time">
              <GlowLyricText :text="line.text" />
            </span>
          </p>
        </TransitionGroup>
      </div>
    </div>
  </div>
</template>

<style scoped>
.cover-scan {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  overflow: hidden;
  color: #e5f3f6;
  background: radial-gradient(ellipse at center, #16262b, #090d10 74%);
}


.cover-scene {
  position: relative;
  isolation: isolate;
  width: min(82vw, 64vh, 640px);
  aspect-ratio: 1;
}

.cover-scan.is-interactive { cursor: grab; touch-action: none; }
.cover-scan.is-interactive:active { cursor: grabbing; }
.cover-scan:focus-visible .cover-scene { outline: 1px solid #9be6ef; outline-offset: 3px; border-radius: 24px; }
.cover-particles {
  position: absolute;
  z-index: 1;
  inset: 0;
  pointer-events: none;
}
.cover-particles canvas {
  position: absolute;
  top: 50%;
  left: 50%;
  width: var(--cover-render-size);
  height: var(--cover-render-size);
  transform: translate(-50%, -50%);
}

.cover-lyrics {
  position: absolute;
  z-index: 2;
  inset: 0;
  pointer-events: none;
  transform-style: preserve-3d;
  --line-step: clamp(48px, 11.5vh, 110px);
}

:global([data-lyric-glow] .cover-scan .cover-lyrics) {
  --lyric-glow-shadow: 0 1px 3px #060b0f,
    0 0 .14em var(--lyric-glow-color),
    0 0 .38em var(--lyric-glow-color),
    0 0 .82em var(--lyric-glow-color);
}

.cover-lyrics p {
  position: absolute;
  left: 50%;
  top: 50%;
  width: min(90vw, 980px);
  margin: 0;
  color: #d4e1e5;
  font-size: clamp(21px, 3.5vw, 44px);
  line-height: 1.2;
  text-align: center;
  overflow-wrap: anywhere;
  text-shadow: 0 1px 5px #060b0f, 0 0 10px #060b0f;
  --depth-ratio: calc(.30 - var(--depth-level) * .055);
  --line-depth: calc(var(--lyric-scene-width, 0px) * var(--depth-ratio));
  --rest-scale: calc(1 - var(--lyric-camera-factor, .88) * var(--depth-ratio));
  transform:
    translate3d(0, calc((var(--line-offset) * var(--line-step) + var(--line-shift, 0px)) * var(--rest-scale)), var(--line-depth))
    translate(-50%, -50%)
    scale(var(--rest-scale));
  transition: transform 380ms cubic-bezier(.2, .72, .25, 1), opacity 260ms ease, color 260ms ease, font-size 300ms ease;
}

.cover-lyrics .lyric-text {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: clip;
  overflow-clip-margin: .92em;
}

.cover-lyrics .cover-line-enter-from,
.cover-lyrics .cover-line-leave-to {
  --line-shift: calc(var(--line-offset) * 11px);
  opacity: 0;
}

/* The per-line 3D transform animates the slot changes. */
.cover-lyrics .cover-line-move { transition: none !important; }

.cover-lyrics .is-current {
  color: #f4fdff;
  font-size: clamp(25px, 4.3vw, 56px);
  font-weight: 700;
}

@media (prefers-reduced-motion: reduce) {
  .cover-lyrics p { transition: none; }
}
</style>
