<script setup lang="ts">
import { computed } from 'vue';
import GlowLyricText from './GlowLyricText.vue';

const props = defineProps<{
  lines: { text: string; time: number }[];
  active: number;
  playing?: boolean;
  backgroundOnly?: boolean;
}>();

const current = computed(() => props.lines[props.active]?.text);
const next = computed(() => props.lines[props.active + 1]?.text);
const emit = defineEmits<{ seek: [time: number] }>();

const radius = 126;
const tilt = 0.36;

function project(x: number, y: number, z: number) {
  return { x, y: y * Math.cos(tilt) + z * Math.sin(tilt), depth: z * Math.cos(tilt) - y * Math.sin(tilt) };
}

function trace(pointAt: (angle: number) => ReturnType<typeof project>, visibleOnly = false): string {
  let previousVisible = false;
  let path = '';
  for (let index = 0; index <= 180; index += 1) {
    const point = pointAt(index * Math.PI / 90);
    const visible = !visibleOnly || point.depth >= 0;
    if (visible) path += `${previousVisible ? 'L' : 'M'}${point.x.toFixed(2)} ${point.y.toFixed(2)}`;
    previousVisible = visible;
  }
  return path;
}

const latitudes = [-60, -35, 0, 35, 60].map(degrees => {
  const latitude = degrees * Math.PI / 180;
  const ringRadius = radius * Math.cos(latitude);
  return trace(angle => project(
    ringRadius * Math.cos(angle), radius * Math.sin(latitude), ringRadius * Math.sin(angle),
  ), true);
});
const meridians = Array.from({ length: 6 }, (_, index) => {
  const longitude = index * Math.PI / 6;
  return trace(angle => project(
    radius * Math.cos(angle) * Math.cos(longitude),
    radius * Math.sin(angle),
    radius * Math.cos(angle) * Math.sin(longitude),
  ), true);
});

const steeringEngines = Array.from({ length: 12 }, (_, index) => {
  const angle = (index + 0.5) * Math.PI / 6;
  const point = project(radius * Math.cos(angle), 0, radius * Math.sin(angle));
  return {
    x: point.x,
    y: point.y,
    angle: Math.atan2(point.y, point.x) * 180 / Math.PI - 90,
    scale: 0.72 + Math.abs(point.depth) / radius * 0.28,
    depth: point.depth,
  };
});
const visibleEngines = steeringEngines.filter(engine => engine.depth > 0);
</script>

<template>
  <div class="planet-theme" :class="{ 'is-playing': playing }">
    <svg class="planet-diagram" viewBox="-310 -245 620 490" aria-hidden="true">
      <defs>
        <radialGradient id="wandering-planet-surface" cx="29%" cy="29%" r="74%">
          <stop stop-color="#24465d" />
          <stop offset="1" stop-color="#091827" />
        </radialGradient>
      </defs>
      <g fill="none" stroke-linejoin="round" stroke-linecap="round">
        <path class="flight-streaks" d="M-267-92h92m-42 36h52m-126 113h106m-60 40h74m324-185h92m-73 176h111" />
        <g transform="rotate(-17)">
        <g class="globe">
          <circle :r="radius" class="globe-rim" />
          <path v-for="path in meridians" :key="path" :d="path" />
          <path v-for="(path, index) in latitudes" :key="path" :d="path" :class="{ equator: index === 2 }" />
        </g>
        <g v-for="(engine, index) in visibleEngines" :key="index" class="steering-engine"
          :transform="`translate(${engine.x} ${engine.y}) rotate(${engine.angle}) scale(${engine.scale})`">
          <path d="M-5-5H5v7l4 9H-9l4-9zM-5 2H5M-9 11H9" />
          <path class="exhaust" d="M-5 15v6m5-6v11m5-11v6" />
        </g>
        </g>
        <g class="main-engine" transform="translate(94 -27) rotate(-73)">
          <path class="engine-shell" d="M-28 0a28 10 0 0 1 56 0l-7 30 25 54h-92l25-54z" />
          <path d="M-28 0a28 10 0 0 0 56 0M-21 30a21 8 0 0 0 42 0M-34 58a34 12 0 0 0 68 0M-12 34l-12 43M12 34l12 43" />
          <ellipse class="engine-nozzle" cy="84" rx="46" ry="18" />
          <ellipse cy="84" rx="35" ry="12" />
          <ellipse cy="84" rx="23" ry="7" />
          <path class="exhaust" d="M-29 101l14 49m-4-47 11 74m-1-72 3 55m35-59-14 49m4-47-11 74m1-72-3 55M0 106v89" />
        </g>
      </g>
    </svg>
    <div v-if="!backgroundOnly && (current || next)" class="planet-lyrics">
      <p v-if="current" class="current"><GlowLyricText :text="current" /></p>
      <button v-if="next" type="button" @click="emit('seek', lines[active + 1].time)">{{ next }}</button>
    </div>
  </div>
</template>

<style scoped>
.planet-theme {
  position: absolute;
  inset: 0;
  overflow: hidden;
  color: #edf8ff;
  background: radial-gradient(ellipse at 50% 46%, #12283c 0%, #091422 44%, #050a11 78%);
}

:global([data-custom-lyric-background]) .planet-theme {
  background: radial-gradient(ellipse at center, #081829a8, #050a11bf);
}

.planet-diagram {
  position: absolute;
  top: 50%;
  left: 50%;
  width: min(92%, 78vh, 780px);
  transform: translate(-50%, -50%);
  overflow: visible;
  pointer-events: none;
}

.globe { stroke: #5ea3c2; stroke-width: 1; }
.globe-rim { fill: url(#wandering-planet-surface); stroke: #a4d8ef; stroke-width: 1.8; }
.equator { stroke: #98daed; stroke-width: 1.6; }
.flight-streaks { stroke: #7298b1; stroke-dasharray: 29 65; opacity: .55; }
.main-engine { stroke: #8bd8f4; stroke-width: 1.7; }
.engine-shell { fill: #17344a; }
.engine-nozzle { fill: #081421; }
.steering-engine { fill: #11273a; stroke: #a2e3f9; stroke-width: 1.25; }
.exhaust { fill: none; stroke: #f6ac78; }
.is-playing .exhaust { animation: thrust 1.6s ease-in-out infinite alternate; }
.is-playing .flight-streaks { animation: slipstream 1.8s linear infinite; }

@keyframes slipstream {
  to { stroke-dashoffset: -94; }
}

@keyframes thrust {
  from { opacity: .45; }
  to { opacity: 1; }
}

.planet-lyrics {
  position: absolute;
  inset: auto 5% 12%;
  text-align: center;
  line-height: 1.35;
  text-shadow: 0 2px 14px #050a11;
}

.current { margin: 0; font-size: clamp(18px, 3.5vw, 36px); font-weight: 650; }
.planet-lyrics button {
  margin-top: 6px;
  padding: 2px 6px;
  border: 0;
  color: #bdd3e5;
  background: transparent;
  font-size: clamp(12px, 2vw, 17px);
  cursor: pointer;
}

@media (prefers-reduced-motion: reduce) {
  .is-playing .exhaust, .is-playing .flight-streaks { animation: none; }
}
</style>
