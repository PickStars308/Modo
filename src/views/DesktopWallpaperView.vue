<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, shallowRef, ref, watch } from 'vue';
import { wallpaperChannelName, type WallpaperContent, type WallpaperMessage } from '../lib/desktopWallpaper';
import { startDesktopIconAnimation, stopDesktopIconAnimation } from '../lib/api';
import { resolveLyricTheme } from '../lib/lyricThemeComponent';
import LyricsEasterEggTheme from '../components/LyricsEasterEggTheme.vue';
import LyricSceneBackdrop from '../components/LyricSceneBackdrop.vue';
import { readCustomBackground, useBackgroundSlideshow, type BackgroundTransition } from '../lib/lyricTheme';

const content = shallowRef<WallpaperContent | null>(null);
const time = ref(0);
const rate = ref(1);
const playing = ref(false);
const theme = computed(() => resolveLyricTheme(content.value?.theme ?? 'backlight'));
const sceneBackgrounds = shallowRef<string[]>([]);
const selectedBackgrounds = computed(() => {
  const index = content.value?.backgroundImage;
  return index == null ? sceneBackgrounds.value : sceneBackgrounds.value.slice(index, index + 1);
});
const { source: sceneBackground, effect: sceneBackgroundEffect } = useBackgroundSlideshow(
  selectedBackgrounds,
  computed(() => content.value?.backgroundInterval ?? 10),
  computed(() => content.value?.backgroundRandomTransition ?? true),
  computed<BackgroundTransition>(() => content.value?.backgroundTransition ?? 'fade'),
);
const backgroundMedia = shallowRef<HTMLImageElement | HTMLVideoElement>();
const activeBackgroundMedia = computed(() =>
  sceneBackground.value && (backgroundMedia.value?.getAttribute('src') === sceneBackground.value
    || (sceneBackgroundEffect.value && backgroundMedia.value instanceof HTMLImageElement))
    ? backgroundMedia.value : undefined);
watch(() => content.value?.backgroundRevision, async (revision, _, onCleanup) => {
  if (revision == null) {
    sceneBackgrounds.value = [];
    backgroundMedia.value = undefined;
    return;
  }
  let stale = false;
  onCleanup(() => { stale = true; });
  try {
    const sources = await readCustomBackground();
    if (!stale) sceneBackgrounds.value = sources;
  } catch {
    // The current theme remains usable if the saved file cannot be read.
  }
});
watch(sceneBackground, () => {
  if (!sceneBackgroundEffect.value) backgroundMedia.value = undefined;
});
const active = computed(() => {
  const lines = content.value?.lines ?? [];
  let index = 0;
  for (let row = 0; row < lines.length && lines[row].time <= time.value; row++) index = row;
  return index;
});

const analyser = shallowRef<AnalyserNode | null>(null);
let spectrum = new Uint8Array(new ArrayBuffer(0));
let mediaTime = 0;
let receivedAt = 0;
let frame = 0;
let channel: BroadcastChannel | undefined;

watch(
  [() => content.value?.video, playing],
  ([video, isPlaying]) => {
    if (video && isPlaying) void startDesktopIconAnimation();
    else void stopDesktopIconAnimation();
  },
  { immediate: true },
);

function tick(now: number): void {
  const estimate = playing.value ? Math.min(.6, Math.max(0, now - receivedAt) / 1000) * rate.value : 0;
  time.value = Math.floor((mediaTime + estimate) * 20) / 20;
  frame = requestAnimationFrame(tick);
}

onMounted(() => {
  channel = new BroadcastChannel(wallpaperChannelName);
  channel.onmessage = ({ data }: MessageEvent<WallpaperMessage>) => {
    if (data.type === 'content') content.value = data.content;
    if (data.type === 'playback') {
      mediaTime = data.time;
      receivedAt = performance.now();
      rate.value = data.rate;
      playing.value = data.playing;
      spectrum = data.bins;
      if (!spectrum.length) analyser.value = null;
      else if (analyser.value?.frequencyBinCount !== spectrum.length ||
          analyser.value.context.sampleRate !== data.sampleRate) {
        // The visualizations only need byte-frequency samples and the FFT configuration.
        analyser.value = {
          frequencyBinCount: spectrum.length,
          fftSize: spectrum.length * 2,
          context: { sampleRate: data.sampleRate },
          getByteFrequencyData(target: Uint8Array) { target.set(spectrum.subarray(0, target.length)); },
        } as AnalyserNode;
      }
    }
  };
  channel.postMessage({ type: 'ready' } satisfies WallpaperMessage);
  frame = requestAnimationFrame(tick);
});

onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  void stopDesktopIconAnimation();
  channel?.close();
});
</script>

<template>
  <main class="fixed inset-0 h-full w-full overflow-hidden bg-surface-base pointer-events-none"
    :data-lyric-glow="content?.glowColor ? (content.glowPerCharacter ? 'characters' : 'line') : undefined"
    :data-custom-lyric-background="activeBackgroundMedia ? '' : undefined"
    :style="{ '--window-radius': '0px', '--lyric-glow-color': content?.glowColor }">
    <LyricsEasterEggTheme v-if="content?.video" :playing="playing" :playback-rate="rate" :fullscreen="true" />
    <template v-else-if="content">
      <LyricSceneBackdrop v-if="sceneBackground" :source="sceneBackground" :effect="sceneBackgroundEffect"
        @ready="backgroundMedia = $event" />
      <component
        :is="theme"
        :key="content.theme"
        :lines="content.lines"
        :active="active"
        :cover="content.cover"
        :glow-color="['rail', 'christmas', 'geometry', 'nightmarket', 'sword-lake'].includes(content.theme) ? content.glowColor : undefined"
        :glow-per-character="['rail', 'christmas', 'geometry', 'nightmarket', 'sword-lake'].includes(content.theme) ? content.glowPerCharacter : undefined"
        :custom-background="['christmas', 'geometry', 'starfield', 'sword-lake'].includes(content.theme) ? Boolean(activeBackgroundMedia) : undefined"
        :background-media="content.theme === 'nightmarket' ? activeBackgroundMedia : undefined"
        :title="content.title"
        :artist="content.artist"
        :analyser="analyser"
        :playing="playing"
        :lyric-style="content.theme === 'backlight' ? content.flowStyle : undefined"
        :track-duration="['christmas', 'retro-future', 'code-rain', 'sword-lake', 'arc-weld', 'blob', 'contour'].includes(content.theme) ? content.trackDuration : undefined"
        :time="content.theme === 'rail' ? Math.floor(time) : ['book', 'retro-future', 'code-rain', 'sword-lake', 'arc-weld', 'blob', 'contour', 'wisteria', 'ripple', 'flight', 'backlight', 'nightmarket', 'christmas', 'starfield'].includes(content.theme) ? time : undefined"
      />
    </template>
  </main>
</template>
