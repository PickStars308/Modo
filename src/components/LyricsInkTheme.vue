<script setup lang="ts">
import GlowLyricText from './GlowLyricText.vue';
import { computed, onBeforeUnmount, onMounted, ref, useId } from 'vue';
import InkLandscape from './InkLandscape.vue';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { text: string; time: number }[];
  active: number;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const fogId = useId();
const motion = matchMedia('(prefers-reduced-motion: reduce)');
const reduced = ref(motion.matches);
const syncMotion = () => { reduced.value = motion.matches; };
onMounted(() => motion.addEventListener('change', syncMotion));
onBeforeUnmount(() => motion.removeEventListener('change', syncMotion));
const line = computed(() => props.lines[props.active]);
const current = ref<SVGFEDisplacementMapElement>();
const eddies = ref<SVGFEDisplacementMapElement>();
const bleed = ref<SVGFEGaussianBlurElement>();
const fringe = ref<SVGFEDisplacementMapElement>();
let frame = 0;
let diffusion = 1;

function flow(element: Element, done: () => void, entering: boolean) {
  cancelAnimationFrame(frame);
  const start = performance.now();
  const from = entering ? 1 : diffusion;
  const target = entering ? 0 : 1;
  const duration = entering ? 940 : 470;
  function advance(now: number) {
    const t = reduced.value ? 1 : Math.min(1, (now - start) / duration);
    const ease = t * t * (3 - 2 * t);
    diffusion = from + (target - from) * ease;
    const d = diffusion;
    // Large currents pull whole strokes while fine eddies curl the thinning edges.
    current.value?.setAttribute('scale', String(155 * d));
    eddies.value?.setAttribute('scale', String(37 * d * d));
    bleed.value?.setAttribute('stdDeviation', String(.55 + 3.2 * d));
    fringe.value?.setAttribute('scale', String(8 + 106 * d));
    (element as HTMLElement).style.opacity = String(1 - d ** 2.7);
    if (t < 1) frame = requestAnimationFrame(advance);
    else done();
  }
  advance(start);
}
function enter(el: Element, done: () => void) { flow(el, done, true); }
function leave(el: Element, done: () => void) { flow(el, done, false); }
function stopFlow() { cancelAnimationFrame(frame); }
onBeforeUnmount(stopFlow);
</script>

<template>
  <div class="ink-theme theme-background-surface">
    <svg width="0" height="0" aria-hidden="true" class="fog-filter">
      <defs>
        <filter :id="fogId" x="-20%" y="-65%" width="140%" height="230%" color-interpolation-filters="sRGB">
          <feTurbulence type="fractalNoise" baseFrequency=".009 .018" numOctaves="2" result="water" />
          <feTurbulence type="turbulence" baseFrequency=".032 .049" numOctaves="2" result="whorls" />
          <feDisplacementMap ref="current" in="SourceGraphic" in2="water" scale="0" xChannelSelector="R" yChannelSelector="G" result="carried" />
          <feDisplacementMap ref="eddies" in="carried" in2="whorls" scale="0" xChannelSelector="B" yChannelSelector="R" result="filaments" />
          <feGaussianBlur in="filaments" stdDeviation="4 2.5" result="haze" />
          <feDisplacementMap ref="fringe" in="haze" in2="water" scale="8" xChannelSelector="B" yChannelSelector="R" result="halo" />
          <feGaussianBlur ref="bleed" in="filaments" stdDeviation=".55" result="core" />
          <feMerge><feMergeNode in="halo" /><feMergeNode in="core" /></feMerge>
        </filter>
      </defs>
    </svg>
    <InkLandscape class="ink-landscape theme-native-background" :cue="backgroundOnly || !line ? undefined : active + ':' + line.text" />
    <div v-if="!backgroundOnly && line" class="line-position">
      <Transition :css="false" appear mode="out-in" @enter="enter" @leave="leave" @enter-cancelled="stopFlow" @leave-cancelled="stopFlow">
        <button :key="active + ':' + line.text" type="button" class="ink-line" @click="emit('seek', line.time)"
          @keydown.enter.prevent="emit('seek', line.time)" @keydown.space.prevent="emit('seek', line.time)">
          <span class="ink-stroke" :style="{ filter: `url(#${fogId})` }"><GlowLyricText :text="line.text || '♪'" /></span>
        </button>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.ink-theme { position: relative; width: 100%; height: 100%; overflow: hidden; background: #899b90; }
.ink-landscape { position: absolute; inset: 0; width: 100%; height: 100%; }
.line-position { position: absolute; inset: 0 8%; display: grid; place-items: center; pointer-events: none; }
.ink-line {
  position: relative;
  pointer-events: auto;
  max-width: 100%;
  padding: .16em .22em;
  border: 0;
  background: none;
  color: #202c25;
  font: 500 clamp(24px, min(15vw, 19vh), 140px)/1.38 'STXingkai', 'KaiTi', 'Kaiti SC', 'Noto Serif CJK SC', serif;
  letter-spacing: .08em;
  overflow-wrap: anywhere;
  text-wrap: balance;
  cursor: pointer;
}
.fog-filter { position: absolute; pointer-events: none; }
.ink-stroke {
  display: block;
  color: #233b30;
  opacity: .76;
}
.ink-line:focus-visible { outline: 1px solid #546457; outline-offset: 5px; }
</style>
