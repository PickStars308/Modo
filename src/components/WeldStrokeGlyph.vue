<script lang="ts">
export type WeldGlyph = { strokes: string[]; medians: [number, number][][]; centerline?: boolean };
</script>

<script setup lang="ts">
import { computed, useId } from 'vue';
import { isMobile } from '../lib/platform';

const props = defineProps<{ glyph: WeldGlyph; progress: number; welded: boolean }>();
const clip = useId();
const metrics = computed(() => props.glyph.medians.map(points => {
  let length = 0;
  const segments = points.slice(1).map(([x, y], index) => {
    const [px, py] = points[index];
    const size = Math.hypot(x - px, y - py);
    length += size;
    return size;
  });
  const path = points.length ? 'M' + points.map(point => point.join(' ')).join('L') : '';
  return { length, segments, path };
}));
const stroke = computed(() => {
  const count = props.glyph.strokes.length;
  const exact = props.progress * count;
  const index = Math.floor(exact);
  const points = props.glyph.medians[index];
  const fraction = exact - index;
  if (!points?.length || index >= count) return { index, path: '', tip: points?.[0], drawnLength: 0, length: 0 };
  const { length, segments, path } = metrics.value[index];
  const drawnLength = length * fraction;
  let remaining = drawnLength;
  let tip = points[0];
  for (let i = 0; i < segments.length; i += 1) {
    const from = points[i], to = points[i + 1];
    const ratio = segments[i] ? Math.min(1, remaining / segments[i]) : 1;
    tip = [from[0] + (to[0] - from[0]) * ratio, from[1] + (to[1] - from[1]) * ratio];
    remaining -= segments[i];
    if (remaining <= 0) break;
  }
  return { index, path, tip, drawnLength, length };
});
const sparks = Array.from({ length: isMobile ? 8 : 26 }, (_, index) => {
  const angle = index * 2.39996;
  const distance = 19 + index % 8 * 9;
  return { x: Math.cos(angle) * distance, y: Math.sin(angle) * distance - 9, delay: -(index * 29 % 178) };
});
</script>

<template>
  <span class="weld-glyph relative inline-block h-[1em] w-[1em] align-[-.10em]" :class="{ 'is-latin': glyph.centerline, 'mobile-render': isMobile }">
    <svg :viewBox="glyph.centerline ? '112 0 800 1024' : '0 0 1024 1024'" class="absolute inset-0 h-full w-full" aria-hidden="true">
      <g transform="translate(0 900) scale(1 -1)">
        <g class="welded-strokes">
          <path v-for="(outline, index) in glyph.strokes" :key="index" :d="outline"
            v-memo="[outline, index >= stroke.index]" class="welded-stroke" :class="{ 'is-pending': index >= stroke.index }" />
        </g>
        <template v-if="stroke.path && stroke.drawnLength > 0">
          <clipPath v-if="!glyph.centerline" :id="clip"><path :d="glyph.strokes[stroke.index]" /></clipPath>
          <path :d="stroke.path" :stroke-dasharray="`${stroke.drawnLength} ${stroke.length}`"
            :clip-path="glyph.centerline ? undefined : `url(#${clip})`" class="hot-stroke" />
        </template>
      </g>
    </svg>
    <span v-if="welded && stroke.tip" class="stroke-tip absolute pointer-events-none"
      :style="{ '--tip-x': `${(stroke.tip[0] - (glyph.centerline ? 112 : 0)) / 1024}em`, '--tip-y': `${(900 - stroke.tip[1]) / 1024}em` }">
      <i v-for="(spark, index) in sparks" :key="index"
        :style="{ '--spark-x': `${spark.x}px`, '--spark-y': `${spark.y}px`, '--spark-delay': `${spark.delay}ms` }"></i>
    </span>
  </span>
</template>

<style scoped>
.weld-glyph.is-latin { width: .78125em; }
.is-latin .welded-stroke {
  fill: none;
  stroke: color-mix(in srgb, #756055, #ff381e calc(var(--heat) * 100%));
  stroke-width: 91;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.is-latin .hot-stroke { stroke-width: 91; }
.welded-stroke {
  fill: color-mix(in srgb, #4c3930, #f12313 calc(var(--heat) * 100%));
  stroke: color-mix(in srgb, #998477, #ff8a32 calc(var(--heat) * 100%));
  stroke-width: 28;
}
.welded-strokes {
  filter: drop-shadow(0 0 calc(var(--heat) * .11em)
    color-mix(in srgb, transparent, #ff3915 calc(var(--heat) * 85%)));
}
.welded-stroke.is-pending { visibility: hidden; }
.hot-stroke { fill: none; stroke: #fff0b5; stroke-width: 190; stroke-linecap: round; stroke-linejoin: round; }
.stroke-tip {
  width: .12em; height: .12em; border-radius: 50%; background: #f8fdff;
  top: 0; left: 0;
  transform: translate3d(calc(var(--tip-x) - .06em), calc(var(--tip-y) - .06em), 0);
  box-shadow: 0 0 .16em .045em #fff, 0 0 .37em .17em #7bcaff, 0 0 .7em .24em #ff741d;
}
.stroke-tip i {
  position: absolute; width: 4px; height: 1px; background: #fff2cd; box-shadow: 0 0 4px #ff6e20;
  animation: stroke-spark 185ms ease-out var(--spark-delay) infinite;
}
@keyframes stroke-spark {
  from { opacity: 1; transform: translate(0, 0); }
  to { opacity: 0; transform: translate(var(--spark-x), var(--spark-y)) scaleX(2.4); }
}
.mobile-render .welded-strokes { filter: none; }
.mobile-render .stroke-tip { box-shadow: 0 0 .24em .10em #7bcaff; }
.mobile-render .stroke-tip i { box-shadow: none; }
@media (prefers-reduced-motion: reduce) {
  .welded-stroke.is-pending { visibility: visible; }
  .hot-stroke, .stroke-tip { display: none; }
}
</style>
