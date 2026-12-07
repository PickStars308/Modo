<script setup lang="ts">
import { ref, watch } from 'vue';

const props = defineProps<{ playing: boolean; fullscreen: boolean; playbackRate: number }>();
const video = ref<HTMLVideoElement | null>(null);
const source = import.meta.env.BASE_URL + 'easter-egg/bydj.mp4';

function syncPlayback(): void {
  const element = video.value;
  if (!element) return;
  element.defaultPlaybackRate = props.playbackRate * 1.2;
  element.playbackRate = props.playbackRate * 1.2;
  if (props.playing) void element.play().catch(() => {});
  else element.pause();
}

watch(() => [props.playing, props.playbackRate], syncPlayback, { flush: 'post' });
</script>

<template>
  <div
    aria-hidden="true"
    class="pointer-events-none overflow-hidden bg-black"
    :class="fullscreen ? 'fixed inset-0 z-20 rounded-[var(--window-radius)]' : 'fixed inset-0 z-0 rounded-[var(--window-radius)]'"
  >
    <video
      ref="video"
      class="h-full w-full rounded-[var(--window-radius)] object-cover"
      :src="source"
      loop
      muted
      playsinline
      preload="auto"
      @canplay="syncPlayback"
    ></video>
    <div class="absolute inset-0" :class="fullscreen ? 'bg-black/45' : 'bg-black/30'"></div>
  </div>
</template>
