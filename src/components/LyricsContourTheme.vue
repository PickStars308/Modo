<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watchPostEffect } from 'vue';
import { useThemeAnimation } from '../lib/themeAnimation';

const props = defineProps<{
  lines?: { time: number; text: string }[];
  active?: number;
  cover?: string;
  title?: string;
  artist?: string;
  time?: number;
  trackDuration?: number;
  backgroundOnly?: boolean;
  preview?: boolean;
}>();

const active = computed(() => props.active ?? -1);
const current = computed(() => props.lines?.[active.value]);
const previous = computed(() => props.lines?.[active.value - 1]);
const next = computed(() => props.lines?.[active.value + 1]);
const currentLine = ref<HTMLElement>();
const currentHeight = ref<number>();

watchPostEffect(onCleanup => {
  const line = currentLine.value;
  if (!line) return;
  const measure = () => { currentHeight.value = line.offsetHeight; };
  const observer = new ResizeObserver(measure);
  observer.observe(line);
  measure();
  onCleanup(() => observer.disconnect());
});
const glyphs = computed(() => Array.from(current.value?.text ?? ''));
const progress = computed(() => {
  const line = current.value;
  if (!line) return 0;
  const end = next.value?.time ?? props.trackDuration ?? line.time + 4;
  const duration = end > line.time ? end - line.time : 4;
  return Math.max(0, Math.min(1, ((props.time ?? line.time) - line.time) / duration)) * glyphs.value.length;
});

const layers = [
  { radii: [165, 149, 163, 176, 151, 169, 173, 152, 164], color: '#c37855', width: 14, segments: '38 9 19 8 18 8', offset: 3, duration: 3200, variation: 10 },
  { radii: [111, 127, 124, 104, 116, 128, 108], color: '#568f86', width: 13, segments: '53 12 24 11', offset: 23, duration: 2600, variation: 9 },
  { radii: [73, 83, 68, 80, 75, 81], color: '#8a78ad', width: 12, duration: 2200, variation: 6 },
  { radii: [43, 30, 46, 33, 40, 35, 44, 36], duration: 2900, variation: 5 },
];
const paths = ref(layers.map(layer => outline(layer.radii)));
const morphs = layers.map(layer => ({ from: layer.radii, to: randomRadii(layer), startedAt: undefined as number | undefined }));
let frame = 0;

function randomRadii(layer: { radii: number[]; variation: number }): number[] {
  return layer.radii.map(radius => radius + (Math.random() * 2 - 1) * layer.variation);
}

function outline(radii: number[]): string {
  const points = radii.map((radius, index) => {
    const angle = index * 2 * Math.PI / radii.length - Math.PI / 2;
    return { x: 200 + Math.cos(angle) * radius, y: 200 + Math.sin(angle) * radius };
  });
  const midpoint = (index: number) => {
    const point = points[index];
    const following = points[(index + 1) % points.length];
    return `${((point.x + following.x) / 2).toFixed(1)} ${((point.y + following.y) / 2).toFixed(1)}`;
  };
  return `M ${midpoint(points.length - 1)} ${points.map((point, index) =>
    `Q ${point.x.toFixed(1)} ${point.y.toFixed(1)} ${midpoint(index)}`).join(' ')} Z`;
}

function animate(now: number): void {
  paths.value = layers.map((layer, index) => {
    const morph = morphs[index];
    morph.startedAt ??= now;
    const progress = Math.min(1, (now - morph.startedAt) / layer.duration);
    const eased = progress * progress * (3 - 2 * progress);
    const path = outline(morph.from.map((radius, point) => radius + (morph.to[point] - radius) * eased));
    if (progress === 1) {
      morph.from = morph.to;
      morph.to = randomRadii(layer);
      morph.startedAt = now;
    }
    return path;
  });
  frame = requestAnimationFrame(animate);
}

const startAnimation = () => {
  if (!props.preview && !window.matchMedia('(prefers-reduced-motion: reduce)').matches && !frame) {
    frame = requestAnimationFrame(animate);
  }
};
const stopAnimation = () => { cancelAnimationFrame(frame); frame = 0; };
useThemeAnimation(startAnimation, stopAnimation);
onBeforeUnmount(stopAnimation);
</script>

<template>
  <div class="stage overflow-hidden" :class="[preview ? 'preview' : 'theme-background-surface absolute inset-0 grid items-center', { 'background-only': backgroundOnly && !preview }]">
    <div v-if="!preview && !backgroundOnly" class="lyrics grid min-w-0 text-left">
        <div v-if="title || artist" class="track-meta grid min-w-0 gap-1">
          <span v-if="title" class="truncate font-semibold" :title="title">{{ title }}</span>
          <span v-if="artist" class="truncate" :title="artist">{{ artist }}</span>
        </div>
      <div class="lyric-window">
        <div class="lyric-stack grid">
          <p class="neighbor m-0 self-end" :role="previous ? 'button' : undefined" :tabindex="previous ? 0 : undefined" :data-lyric-seek="previous?.time">{{ previous?.text }}</p>
          <div class="current-slot grid items-center" :style="{ blockSize: currentHeight == null ? undefined : `${currentHeight}px` }">
            <Transition name="phrase">
              <p v-if="current" :key="`${active}:${current.time}:${current.text}`" ref="currentLine" class="current m-0" role="button" tabindex="0" :data-lyric-seek="current.time">
                <span class="sr-only">{{ current.text }}</span>
                <span aria-hidden="true"><span v-for="(glyph, index) in glyphs" :key="index" class="glyph"
                  :class="{ lit: progress > index }">{{ glyph }}</span></span>
              </p>
            </Transition>
          </div>
          <p class="neighbor m-0 self-start" :role="next ? 'button' : undefined" :tabindex="next ? 0 : undefined" :data-lyric-seek="next?.time">{{ next?.text }}</p>
        </div>
      </div>
        <div v-if="title || artist" class="track-meta grid gap-1" aria-hidden="true">
          <span class="font-semibold">异色靶心</span>
          <span lang="en">CONTOUR</span>
        </div>
    </div>
    <div class="target-position grid min-w-0 justify-items-center" aria-hidden="true">
      <div class="target-frame relative w-full">
        <svg class="target block w-full" viewBox="0 0 400 400">
          <path v-for="(layer, index) in layers" :key="index" :d="paths[index]" pathLength="100"
            :fill="layer.color ? 'none' : '#000'" :stroke="layer.color" :stroke-width="layer.width"
            :stroke-dasharray="layer.segments" :stroke-dashoffset="layer.offset" stroke-linecap="round" />
        </svg>
        <img v-if="cover && !preview" :src="cover" alt="" draggable="false"
          class="target-cover pointer-events-none absolute aspect-square rounded-md object-cover" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.stage {
  --column-gap: clamp(6px, 3vw, 60px);
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  column-gap: var(--column-gap);
  padding-inline: clamp(14px, 8vw, 140px);
  background: #c2ad90;
  color: #302820;
}
.lyrics { grid-column: 1; grid-template-rows: auto minmax(0, 1fr) auto; align-self: stretch; min-height: 0; padding-block: clamp(12px, 12vh, 120px); gap: clamp(8px, 2vw, 26px); overflow-wrap: anywhere; }
.lyrics > .track-meta:first-child { grid-row: 1; }
.lyric-window { grid-row: 2; min-height: 0; overflow: auto; scrollbar-width: thin; }
.lyric-stack { min-height: 100%; grid-template-rows: 1fr auto 1fr; gap: clamp(8px, 2vw, 26px); }
.lyrics > .track-meta:last-child { grid-row: 3; }
.current-slot { grid-template: minmax(0, 1fr) / minmax(0, 1fr); transition: block-size 360ms cubic-bezier(.22, .61, .36, 1); }
.current-slot > p { grid-area: 1 / 1; }
.current, .neighbor { padding-inline-start: clamp(9px, 1.4vw, 22px); border-inline-start: 3px solid transparent; white-space: pre-line; }
.current { border-inline-start-color: #6e5945; font-size: clamp(18px, 4vw, 68px); font-weight: 750; line-height: 1.25; }
.glyph {
  background-color: transparent;
  transition: background-color 220ms ease-out, color 220ms ease-out;
}
.glyph.lit {
  background-color: #faf9f5;
  color: #292621;
}
.neighbor { min-block-size: 2lh; font-size: clamp(11px, 1.55vw, 22px); color: #665547; }
.track-meta {
  padding-inline-start: calc(clamp(9px, 1.4vw, 22px) + 3px);
  color: #655345;
  font-size: clamp(11px, 1.25vw, 17px);
  letter-spacing: .07em;
}
.target-position { grid-area: 1 / 2; transition: transform 650ms cubic-bezier(.22, .61, .36, 1); }
.background-only .target-position { transform: translateX(calc(-50% - var(--column-gap) / 2)); }
.target-frame { max-width: min(100%, 76vh); }
.target-cover {
  inset-block-start: 3%;
  inset-inline-end: 3%;
  width: 29%;
  transform: rotate(-8deg);
  box-shadow: 0 5px 16px #30282050;
}
.target { filter: drop-shadow(0 1px 1px #4f39294d); }
.target path { transform-box: view-box; transform-origin: center; }
.stage:not(.preview) .target path:nth-child(1) { animation: target-turn 22s linear infinite; }
.stage:not(.preview) .target path:nth-child(2) { animation: target-turn 16s linear infinite reverse; }
.stage:not(.preview) .target path:nth-child(3) { animation: target-turn 28s linear infinite; }
.stage:not(.preview) .target path:nth-child(4) { animation: target-turn 19s linear infinite reverse; }
@keyframes target-turn { to { transform: rotate(1turn); } }
.phrase-enter-active, .phrase-leave-active { transition: opacity 320ms ease, transform 320ms ease; }
.phrase-enter-from { opacity: 0; transform: translateY(10px); }
.phrase-leave-to { opacity: 0; transform: translateY(-10px); }
.preview { display: grid; grid-template-columns: minmax(0, 1fr); place-items: center; padding: 0; }
.preview .target-position { grid-area: auto; }
.preview .target { width: auto; height: 100%; max-height: 100px; }
@media (prefers-reduced-motion: reduce) {
  .target-position, .current-slot, .phrase-enter-active, .phrase-leave-active, .glyph { transition: none; }
  .stage:not(.preview) .target path:nth-child(n) { animation: none; }
}
</style>
