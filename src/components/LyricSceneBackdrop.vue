<script setup lang="ts">
import type { BackgroundTransition } from '../lib/lyricTheme';

const props = defineProps<{ source: string; effect?: BackgroundTransition }>();
const emit = defineEmits<{ ready: [media: HTMLImageElement | HTMLVideoElement]; failed: [] }>();

function onImageReady(event: Event): void {
  const image = event.currentTarget as HTMLImageElement;
  if (image.getAttribute('src') === props.source) emit('ready', image);
}
</script>

<template>
  <div class="scene-backdrop" aria-hidden="true">
    <video v-if="source.startsWith('data:video/')" :key="source" :src="source" autoplay muted loop playsinline
      @loadeddata="emit('ready', $event.currentTarget as HTMLVideoElement)" @error="emit('failed')" />
    <Transition v-else name="scene-image" :css="Boolean(effect)">
      <img :key="source" :src="source" :data-effect="effect" alt=""
        @load="onImageReady" @error="emit('failed')" />
    </Transition>
  </div>
</template>

<style scoped>
.scene-backdrop { position: absolute; inset: 0; overflow: hidden; isolation: isolate; pointer-events: none; background: #101116; }
.scene-backdrop::after {
  content: '';
  position: absolute;
  inset: 0;
  z-index: 2;
  background: linear-gradient(180deg, rgb(0 0 0 / 48%), rgb(0 0 0 / 35%) 38%, rgb(0 0 0 / 55%));
}
img, video { position: absolute; inset: 0; display: block; width: 100%; height: 100%; object-fit: cover; }

@property --scene-blind-open {
  syntax: '<percentage>';
  initial-value: 0%;
  inherits: false;
}

.scene-image-enter-active {
  z-index: 1;
  animation: background-fade 720ms ease-in-out both;
}
.scene-image-leave-active { transition: opacity 720ms steps(1, end); }
.scene-image-leave-to { opacity: 0; }
.scene-image-enter-active[data-effect='blinds'] {
  mask-image: repeating-linear-gradient(to bottom, #000 0 var(--scene-blind-open), transparent var(--scene-blind-open) 12.5%);
  animation-name: background-blinds;
}
.scene-image-enter-active[data-effect='wipe'] { animation-name: background-wipe; }
.scene-image-enter-active[data-effect='iris'] { animation-name: background-iris; }
.scene-image-enter-active[data-effect='zoom'] { animation-name: background-zoom; }
.scene-image-enter-active[data-effect='slide'] { animation-name: background-slide; }

@keyframes background-fade { from { opacity: 0; } to { opacity: 1; } }
@keyframes background-blinds { from { --scene-blind-open: 0%; } to { --scene-blind-open: 12.5%; } }
@keyframes background-wipe { from { clip-path: inset(0 100% 0 0); } to { clip-path: inset(0); } }
@keyframes background-iris { from { clip-path: circle(0%); } to { clip-path: circle(72%); } }
@keyframes background-zoom { from { opacity: 0; transform: scale(1.08); } to { opacity: 1; transform: scale(1); } }
@keyframes background-slide { from { transform: translateY(100%); } to { transform: translateY(0); } }

@media (prefers-reduced-motion: reduce) {
  .scene-image-enter-active { animation: none !important; }
  .scene-image-leave-active { transition: none; }
}
</style>
