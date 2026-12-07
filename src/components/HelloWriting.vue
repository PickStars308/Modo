<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useId, watch } from 'vue';
import { GLYPH_HEIGHT } from '../lib/helloGlyphs';
import { layoutText } from '../lib/helloLayout';

interface Props {

  text?: string;

  height?: number;

  strokeWidth?: number;

  color?: string;

  gradient?: string[];

  animateGradient?: boolean;

  duration?: number;

  delay?: number;
  autoplay?: boolean;
  loop?: boolean;
  startOnVisible?: boolean;
  ariaLabel?: string;
}

const props = withDefaults(defineProps<Props>(), {
  text: 'hello',
  height: 96,
  strokeWidth: 1.9,
  color: '#f5f5f7',
  gradient: () => [],
  animateGradient: true,
  duration: 2400,
  delay: 260,
  autoplay: true,
  loop: false,
  startOnVisible: true,
  ariaLabel: '',
});

const emit = defineEmits<{ start: []; done: [] }>();

const svg = ref<SVGSVGElement | null>(null);
const layout = computed(() => layoutText(props.text));
const gradientId = `hello-grad-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;

const pad = computed(() => Math.max(props.strokeWidth, 1) * 1.6);
const viewBox = computed(() => {
  const width = Math.max(layout.value.width, 1) + pad.value * 2;
  return `${-pad.value} ${-pad.value} ${width} ${GLYPH_HEIGHT + pad.value * 2}`;
});
const widthPx = computed(() => {
  const width = Math.max(layout.value.width, 1) + pad.value * 2;
  return Math.round((props.height * width) / (GLYPH_HEIGHT + pad.value * 2));
});
const strokePaint = computed(() =>
  props.gradient.length > 0 ? `url(#${gradientId})` : props.color,
);

let animations: Animation[] = [];
let observer: IntersectionObserver | null = null;
let loopTimer: number | undefined;
let disposed = false;

function strokePaths(): SVGPathElement[] {
  return svg.value ? Array.from(svg.value.querySelectorAll<SVGPathElement>('path')) : [];
}

function reducedMotion(): boolean {
  return typeof window !== 'undefined' && window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}

function stop(): void {
  window.clearTimeout(loopTimer);
  for (const animation of animations) animation.cancel();
  animations = [];
}

function showFinalFrame(): void {
  for (const path of strokePaths()) {
    const length = path.getTotalLength();
    path.style.strokeDasharray = `${length}`;
    path.style.strokeDashoffset = '0';
  }
}

function hideAll(): void {
  for (const path of strokePaths()) {
    const length = path.getTotalLength();
    path.style.strokeDasharray = `${length}`;
    path.style.strokeDashoffset = `${length}`;
  }
}

async function play(): Promise<void> {
  stop();
  const paths = strokePaths();
  if (!paths.length) return;

  const lengths = paths.map((path) => path.getTotalLength());
  const total = lengths.reduce((sum, length) => sum + length, 0);
  hideAll();

  if (reducedMotion() || props.duration <= 0) {
    showFinalFrame();
    emit('done');
    return;
  }

  emit('start');
  const msPerUnit = total > 0 ? props.duration / total : 0;
  let cursor = props.delay;

  paths.forEach((path, index) => {
    const duration = Math.max(45, lengths[index] * msPerUnit);
    const animation = path.animate(
      [{ strokeDashoffset: `${lengths[index]}` }, { strokeDashoffset: '0' }],
      { duration, delay: cursor, easing: 'linear', fill: 'both' },
    );
    animations.push(animation);
    cursor += duration;
  });

  try {
    await animations[animations.length - 1].finished;
    if (disposed) return;
    if (props.loop) {
      loopTimer = window.setTimeout(() => void play(), 650);
    } else {
      emit('done');
    }
  } catch {
  }
}

function reset(): void {
  stop();
  hideAll();
}

function finish(): void {
  stop();
  showFinalFrame();
}

defineExpose({ play, reset, finish });

async function setup(): Promise<void> {
  await nextTick();
  hideAll();
  if (!props.autoplay) return;

  if (props.startOnVisible && typeof IntersectionObserver !== 'undefined') {
    observer?.disconnect();
    observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          observer?.disconnect();
          observer = null;
          void play();
        }
      },
      { threshold: 0.25 },
    );
    if (svg.value) observer.observe(svg.value);
    return;
  }

  void play();
}

onMounted(setup);
onBeforeUnmount(() => {
  disposed = true;
  stop();
  observer?.disconnect();
  observer = null;
});

watch(
  () => props.text,
  () => {
    stop();
    void setup();
  },
);
</script>

<template>
  <svg
    ref="svg"
    class="block overflow-visible"
    :class="gradient.length > 0 && animateGradient ? 'animate-[hue_16s_linear_infinite] motion-reduce:animate-none' : ''"
    :viewBox="viewBox"
    :height="height"
    :width="widthPx"
    :stroke="strokePaint"
    :stroke-width="strokeWidth"
    role="img"
    :aria-label="ariaLabel || text"
    fill="none"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <defs v-if="gradient.length > 0">
      <linearGradient
        :id="gradientId"
        gradientUnits="userSpaceOnUse"
        x1="0"
        y1="0"
        :x2="layout.width"
        :y2="GLYPH_HEIGHT"
      >
        <stop
          v-for="(stop, index) in gradient"
          :key="`${stop}-${index}`"
          :offset="`${(index / Math.max(gradient.length - 1, 1)) * 100}%`"
          :stop-color="stop"
        />
      </linearGradient>
    </defs>

    <path v-for="stroke in layout.strokes" :key="stroke.key" class="fill-none" :d="stroke.d" />
  </svg>
</template>
