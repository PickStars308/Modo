<script setup lang="ts">
import { computed } from 'vue';
import RailNightCanvas from './RailNightCanvas.vue';
import RailParticleLyric from './RailParticleLyric.vue';
const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { text: string; time: number }[];
  active: number;
  time?: number;
  cover: string;
  glowColor?: string;
  glowPerCharacter?: boolean;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const line = computed(() => props.lines[props.active]);
const timecode = computed(() => {
  const seconds = Math.max(0, Math.floor(props.time ?? line.value?.time ?? 0));
  return [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map(part => String(part).padStart(2, '0')).join(':');
});
</script>

<template>
  <div class="rail-theme theme-background-surface">
    <RailNightCanvas class="rail-scene theme-native-background" />
    <div class="viewfinder">
      <div class="camera-status" aria-hidden="true">
      <span class="corner top-left"></span>
      <span class="corner top-right"></span>
      <span class="corner bottom-left"></span>
      <span class="corner bottom-right"></span>
      <span class="live"><span class="live-dot"></span>LIVE</span>
      <span class="tape-counter"><span>SP</span>{{ timecode }}</span>
      <span class="exposure"><span>1/60 · F2.8</span><span>GAIN +12 dB</span></span>
      </div>
      <div v-if="title || artist" class="track-info">
        <div v-if="title" class="track-title" :title="title">{{ title }}</div>
        <div v-if="artist" class="track-artist" :title="artist">{{ artist }}</div>
      </div>
    </div>
    <RailParticleLyric v-if="!backgroundOnly && line" :key="active" :text="line.text || '♪'"
      :glow-color="glowColor || ''" :glow-per-character="glowPerCharacter"
      @seek="emit('seek', line.time)" />
  </div>
</template>

<style scoped>
.rail-theme { position: relative; width: 100%; height: 100%; overflow: hidden; background: #071027; }
.rail-scene { position: absolute; inset: 0; width: 100%; height: 100%; }
.viewfinder {
  position: absolute;
  inset: clamp(16px, 4vw, 48px);
  color: #f3ecdf;
  pointer-events: none;
}
.corner {
  position: absolute;
  width: clamp(16px, 3vw, 34px);
  height: clamp(16px, 3vw, 34px);
  border: 2px solid #f3ecdfba;
}
.top-left { top: 0; left: 0; border-right: 0; border-bottom: 0; }
.top-right { top: 0; right: 0; border-left: 0; border-bottom: 0; }
.bottom-left { bottom: 0; left: 0; border-right: 0; border-top: 0; }
.bottom-right { bottom: 0; right: 0; border-left: 0; border-top: 0; }
.live, .tape-counter, .exposure, .track-info {
  position: absolute;
  font: 600 clamp(11px, 1.3vw, 17px) 'IBM Plex Mono', monospace;
  letter-spacing: .12em;
  text-shadow: 0 1px 4px #000;
}
.live { top: 12px; left: 14px; display: flex; align-items: center; gap: 8px; }
.tape-counter { top: 12px; right: 14px; display: flex; gap: .8em; font-variant-numeric: tabular-nums; }
.tape-counter span, .exposure, .track-artist { color: #e0d6c5; }
.exposure { right: 14px; bottom: 12px; display: grid; gap: 4px; text-align: right; }
.track-info { left: 14px; bottom: 12px; max-width: min(65%, calc(100% - 131px)); letter-spacing: .03em; }
.track-title, .track-artist { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.track-title { font-size: clamp(13px, 1.5vw, 20px); }
.track-artist { margin-top: 3px; font-weight: 400; }
.live-dot {
  width: .6em;
  height: .6em;
  border-radius: 50%;
  background: #ff464d;
  box-shadow: 0 0 9px #ff464daa;
  animation: live-pulse 1.4s ease-in-out infinite alternate;
}
@keyframes live-pulse { to { opacity: .4; } }
@media (prefers-reduced-motion: reduce) { .live-dot { animation: none; } }
</style>
