<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from '../lib/liquidGlassSurface';
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { isAndroid, isMobile } from '../lib/platform';
import { desktopWallpaperEnabled } from '../lib/desktopWallpaper';
import LiquidGlass from './LiquidGlass.vue';


interface QualityItem {
  id: string;
  name: string;
}

interface Playlist {
  id: number;
  name: string;
}

const props = defineProps<{
  hidden: boolean;
  immersive: boolean;
  showLyrics: boolean;
  showLyricStyles: boolean;
  /// 环绕模式下显示「环绕对象」切换按钮。
  showOrbitAnchors?: boolean;

  playing: boolean;
  progress: number;
  currentTime: number;
  duration: number;
  climax: number;
  title: string;
  artist: string;
  cover: string;
  qualityName: string;
  qualityId: string;
  playbackRates: number[];
  qualities: QualityItem[];
  playMode: string;
  /// 当前曲目是否已红心（网易云「我喜欢的音乐」）。
  liked?: boolean;
  /// 该平台是否支持红心；不支持时按钮不显示。
  canLike?: boolean;
  /// 可收藏到的歌单（网易云自建歌单）。
  playlists?: Playlist[];
  analyser: AnalyserNode | null;
  accentColors: string[];
}>();

const emit = defineEmits<{
  toggle: [];
  seek: [value: number];
  move: [step: number];
  cycleMode: [];
  toggleLike: [];
  saveToPlaylist: [playlistId: number];
  openOrbitAnchors: [];
  selectQuality: [id: string];
  openLyrics: [];
  toggleImmersive: [];
  openQueue: [];
  openLyricStyles: [];
}>();

const volume = defineModel<number>('volume', { required: true });
const playbackRate = defineModel<number>('playbackRate', { required: true });
const fadein = defineModel<number>('fadein', { required: true });
const fadeout = defineModel<number>('fadeout', { required: true });

const showVolume = ref(false);

const showQuality = ref(false);
const showSaveMenu = ref(false);
const showPlaybackRate = ref(false);
const rateTrigger = ref<HTMLButtonElement | null>(null);

function closePlaybackRateOnBlur(event: FocusEvent): void {
  const container = event.currentTarget as HTMLElement;
  if (!container.contains(event.relatedTarget as Node | null)) showPlaybackRate.value = false;
}

function choosePlaybackRate(rate: number): void {
  playbackRate.value = rate;
  showPlaybackRate.value = false;
  rateTrigger.value?.focus();
}
const canvas = ref<HTMLCanvasElement | null>(null);

let volumeTimer: number | undefined;
let qualityTimer: number | undefined;
let frame = 0;

function openVolume(): void {
  window.clearTimeout(volumeTimer);
  showVolume.value = true;
}

function closeVolume(): void {
  volumeTimer = window.setTimeout(() => {
    showVolume.value = false;
  }, 140);
}

function openQuality(): void {
  window.clearTimeout(qualityTimer);
  showQuality.value = true;
}

function closeQuality(): void {
  qualityTimer = window.setTimeout(() => {
    showQuality.value = false;
  }, 140);
}

function popEnter(el: Element, done: () => void): void {
  el.animate(
    [
      { opacity: 0, translate: '0 6px' },
      { opacity: 1, translate: '0 0' },
    ],
    { duration: 150, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
  ).onfinish = () => done();
}

function popLeave(el: Element, done: () => void): void {
  el.animate(
    [
      { opacity: 1, translate: '0 0' },
      { opacity: 0, translate: '0 4px' },
    ],
    { duration: 110, easing: 'ease-in' },
  ).onfinish = () => done();
}

function formatTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds <= 0) return '0:00';
  const total = Math.floor(seconds);
  return Math.floor(total / 60) + ':' + String(total % 60).padStart(2, '0');
}

const played = computed(() => Math.min(1, Math.max(0, props.progress / 100)));

function draw(): void {
  const target = canvas.value;
  if (!target) return;
  const ratio = window.devicePixelRatio || 1;
  const width = target.clientWidth;
  const height = target.clientHeight;
  if (width === 0 || height === 0) return;
  if (target.width !== Math.floor(width * ratio) || target.height !== Math.floor(height * ratio)) {
    target.width = Math.floor(width * ratio);
    target.height = Math.floor(height * ratio);
  }
  const context = target.getContext('2d');
  if (!context) return;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);

  const center = height / 2;
  const analyser = props.analyser;
  const bars = Math.max(24, Math.min(200, Math.floor(width / 5)));
  const gap = 1.5;
  const barWidth = Math.max(0.8, (width - gap * (bars - 1)) / bars);

  let bins: Uint8Array<ArrayBuffer> | null = null;
  if (analyser) {
    bins = new Uint8Array(new ArrayBuffer(analyser.frequencyBinCount));
    analyser.getByteFrequencyData(bins);
  }

  const centerIndex = (bars - 1) / 2;
  for (let i = 0; i < bars; i += 1) {
    let value = 0;
    if (bins) {
      const distance = Math.abs(i - centerIndex) / Math.max(1, centerIndex);
      const ratio = Math.max(0, 1 - distance);
      const startBin = 2;
      const endBin = Math.floor(bins.length * 0.72);
      const index = Math.floor(startBin + Math.pow(ratio, 1.8) * (endBin - startBin));
      const weight = 0.22 + 0.78 * Math.pow(ratio, 0.9);
      value = Math.min(1, Math.pow(bins[index] / 255, 0.8) * 1.25 * weight);
    }
    const half = Math.max(0.7, (value * (height - 6)) / 2);
    context.fillStyle = i / bars <= played.value ? accentGradient(context, width) : 'rgba(255,255,255,0.18)';
    context.beginPath();
    context.roundRect(i * (barWidth + gap), center - half, barWidth, half * 2, 0.8);
    context.fill();
  }

  context.strokeStyle = 'rgba(255,255,255,0.35)';
  context.lineWidth = 1;
  context.beginPath();
  context.moveTo(0, center);
  context.lineTo(width, center);
  context.stroke();

  context.fillStyle = 'rgba(255,255,255,0.95)';
  context.beginPath();
  context.arc(played.value * width, center, 3, 0, Math.PI * 2);
  context.fill();
}

function accentGradient(context: CanvasRenderingContext2D, width: number): CanvasGradient | string {
  const colors = props.accentColors;
  if (!colors || colors.length === 0) return 'rgba(255,255,255,0.85)';
  const phase = (performance.now() / 9000) % 1;
  const gradient = context.createLinearGradient(-width * phase, 0, width * (1 - phase), 0);
  colors.forEach((color, index) => {
    gradient.addColorStop(index / Math.max(1, colors.length - 1), color);
  });
  return gradient;
}

function loop(): void {
  draw();
  frame = requestAnimationFrame(loop);
}

onMounted(() => {
  frame = requestAnimationFrame(loop);
});

onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  window.clearTimeout(volumeTimer);
  window.clearTimeout(qualityTimer);
});
</script>

<template>
  <Transition :css="false" @enter="popEnter" @leave="popLeave">
    <div
      class="pointer-events-none absolute inset-x-0 bottom-5 z-30 flex justify-center px-2 transition-all duration-300 sm:px-6"
      :class="hidden ? 'translate-y-[180%] opacity-0' : 'translate-y-0 opacity-100'"
      :inert="hidden"
    >
      <div class="player-layout w-full max-w-[488px] lg:max-w-[856px]">
        <button v-liquid-glass type="button" class="player-side player-side-left liquid-glass"
          aria-label="播放列表" title="播放列表" @click="emit('openQueue')">
          <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4 6h16M4 11h16M4 16h8m4-2 4 3-4 3z" />
          </svg>
        </button>
        <LiquidGlass
          class="player-console pointer-events-auto relative flex items-center gap-1.5 rounded-2xl border border-white/15 bg-white/8 px-2 pb-4 pt-1 lg:gap-4 lg:px-4 lg:pb-12 lg:pt-3 shadow-[0_24px_60px_rgba(0,0,0,0.6),0_0_0_1px_rgba(255,255,255,0.05)]"
        >
          <div
            role="button"
            tabindex="0"
            class="flex min-w-0 flex-1 items-center gap-1.5 text-left lg:gap-4"
            aria-label="歌词"
            @click="emit('openLyrics')"
            @keydown.enter.prevent="emit('openLyrics')"
          >
            <div class="h-7 w-7 shrink-0 overflow-hidden rounded-lg bg-white/[0.06] lg:h-11 lg:w-11">
              <img v-if="cover" :src="cover" alt="" class="h-full w-full object-cover" />
            </div>

            <div class="min-w-0 flex-1">
              <p class="m-0 truncate text-[10px] text-ink lg:text-xs">{{ title }}</p>
              <p class="m-0 mt-0.5 truncate text-[8px] text-ink-faint lg:text-[10px]">{{ artist }}</p>
            </div>
          </div>

          <div class="flex shrink-0 items-center gap-0.5 lg:gap-2">
            <div
              role="button"
              tabindex="0"
              class="grid h-5 w-5 place-items-center rounded-full text-ink-dim transition hover:bg-white/6 hover:text-ink lg:h-8 lg:w-8"
              aria-label="上一首"
              @click="emit('move', -1)"
            >
              <svg class="h-4 w-4 fill-current" viewBox="0 0 24 24"><path d="M7 6h2v12H7zM19 6v12L9.5 12z" /></svg>
            </div>
            <div
              role="button"
              tabindex="0"
              class="grid h-7 w-7 place-items-center rounded-full bg-white/90 text-[#101014] transition duration-150 hover:brightness-105 active:scale-90 lg:h-10 lg:w-10"
              :aria-label="playing ? '暂停' : '播放'"
              @click="emit('toggle')"
            >
              <svg v-if="playing" class="h-4 w-4 fill-current" viewBox="0 0 24 24">
                <path d="M7 5h4v14H7zM13 5h4v14h-4z" />
              </svg>
              <svg v-else class="ml-0.5 h-4 w-4 fill-current" viewBox="0 0 24 24"><path d="M8 5v14l11-7z" /></svg>
            </div>
            <div
              role="button"
              tabindex="0"
              class="grid h-5 w-5 place-items-center rounded-full text-ink-dim transition hover:bg-white/6 hover:text-ink lg:h-8 lg:w-8"
              aria-label="下一首"
              @click="emit('move', 1)"
            >
              <svg class="h-4 w-4 fill-current" viewBox="0 0 24 24"><path d="M15 6h2v12h-2zM5 6l9.5 6L5 18z" /></svg>
            </div>
          </div>

          <div class="relative shrink-0">
            <div
              role="button"
              tabindex="0"
              class="hidden items-center gap-1 rounded-full border border-white/15 px-2 py-0.5 text-[9px] text-ink-dim transition hover:bg-white/10 hover:text-ink lg:flex lg:px-2.5 lg:py-1 lg:text-[10px]"
              :aria-label="'音质：' + qualityName"
              @mouseenter="openQuality"
              @mouseleave="closeQuality"
            >
              {{ qualityName }}
            </div>

            <Transition name="control-popup">
              <div v-liquid-glass
                v-if="showQuality"
                class="control-popup absolute bottom-[calc(100%+30px)] left-1/2 z-20 max-h-[60vh] w-[132px] overflow-y-auto rounded-xl border border-white/15 bg-white/10 p-1 shadow-[0_18px_40px_rgba(0,0,0,0.5)]"
                @mouseenter="openQuality"
                @mouseleave="closeQuality"
              >
                <div
                  v-for="item in qualities"
                  :key="item.id"
                  role="button"
                  tabindex="0"
                  class="flex items-center justify-between rounded-lg px-2.5 py-1.5 text-[11px] transition"
                  :class="qualityId === item.id ? 'bg-white/10 text-ink' : 'text-ink-dim hover:bg-white/6 hover:text-ink'"
                  @click="emit('selectQuality', item.id); showQuality = false"
                >
                  {{ item.name }}
                </div>
              </div>
            </Transition>
          </div>

          <div
            class="relative shrink-0"
            @focusout="closePlaybackRateOnBlur"
            @keydown.space.stop
            @keydown.esc.stop.prevent="showPlaybackRate = false; rateTrigger?.focus()"
          >
            <button
              ref="rateTrigger"
              type="button"
              class="rounded-full border border-white/15 bg-transparent px-1.5 py-0.5 text-[9px] text-ink-dim transition hover:bg-white/10 hover:text-ink lg:px-2.5 lg:py-1 lg:text-[10px]"
              :aria-label="'播放倍速 ' + playbackRate + ' 倍'"
              :aria-expanded="showPlaybackRate"
              @click="showPlaybackRate = !showPlaybackRate"
            >{{ playbackRate }}×</button>
            <Transition name="control-popup">
              <div v-liquid-glass
                v-if="showPlaybackRate"
                class="control-popup absolute bottom-[calc(100%+30px)] left-1/2 z-20 grid w-[100px] gap-0.5 rounded-xl border border-white/15 bg-white/10 p-1 shadow-[0_18px_40px_rgba(0,0,0,0.5)]"
                role="group"
                aria-label="播放倍速"
              >
                <button
                  v-for="rate in playbackRates"
                  :key="rate"
                  type="button"
                  :aria-pressed="playbackRate === rate"
                  class="rounded-lg border-0 px-2 py-1.5 text-left text-xs transition hover:bg-white/10 hover:text-ink"
                  :class="playbackRate === rate ? 'bg-white/12 text-ink' : 'bg-transparent text-ink-dim'"
                  @click="choosePlaybackRate(rate)"
                >{{ rate }}×</button>
              </div>
            </Transition>
          </div>

          <div v-if="canLike && playlists && playlists.length" class="relative shrink-0">
            <div
              role="button"
              tabindex="0"
              class="grid h-7 w-6 place-items-center rounded-full text-ink-dim transition hover:bg-white/6 hover:text-ink sm:w-7"
              aria-label="收藏到歌单"
              title="收藏到歌单"
              :aria-expanded="showSaveMenu"
              @click="showSaveMenu = !showSaveMenu"
              @keydown.enter.prevent="showSaveMenu = !showSaveMenu"
              @keydown.space.prevent="showSaveMenu = !showSaveMenu"
              @keydown.esc.prevent="showSaveMenu = false"
            >
              <svg class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 5v14M5 12h14" stroke-linecap="round" />
              </svg>
            </div>
            <div v-if="showSaveMenu" class="fixed inset-0 z-10" @click="showSaveMenu = false"></div>
            <Transition name="control-popup">
              <div v-liquid-glass
                v-if="showSaveMenu"
                class="control-popup absolute bottom-[calc(100%+30px)] left-1/2 z-20 max-h-[60vh] w-[168px] overflow-y-auto rounded-xl border border-white/15 bg-white/10 p-1 shadow-[0_18px_40px_rgba(0,0,0,0.5)]"
                role="group"
                aria-label="收藏到歌单"
              >
                <button
                  v-for="item in playlists"
                  :key="item.id"
                  type="button"
                  class="block w-full truncate rounded-lg border-0 bg-transparent px-2.5 py-1.5 text-left text-[11px] text-ink-dim transition hover:bg-white/6 hover:text-ink"
                  :title="item.name"
                  @click="emit('saveToPlaylist', item.id); showSaveMenu = false"
                >{{ item.name }}</button>
              </div>
            </Transition>
          </div>

          <div v-if="canLike" class="relative shrink-0">
            <div
              role="button"
              tabindex="0"
              class="grid h-7 w-6 place-items-center rounded-full transition sm:w-7"
              :class="liked ? 'text-[#f56c6c] hover:bg-white/6' : 'text-ink-dim hover:bg-white/6 hover:text-ink'"
              :aria-label="liked ? '取消喜欢' : '喜欢'"
              :aria-pressed="liked === true"
              :title="liked ? '取消喜欢' : '喜欢'"
              @click="emit('toggleLike')"
              @keydown.enter.prevent="emit('toggleLike')"
              @keydown.space.prevent="emit('toggleLike')"
            >
              <svg v-if="liked" class="h-4 w-4 fill-current" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 20.5 4.6 13c-2-2-2-5.3 0-7.3a5.2 5.2 0 0 1 7.4 0l.5.6.5-.6a5.2 5.2 0 0 1 7.4 7.3z" />
              </svg>
              <svg v-else class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 20.5 4.6 13c-2-2-2-5.3 0-7.3a5.2 5.2 0 0 1 7.4 0l.5.6.5-.6a5.2 5.2 0 0 1 7.4 7.3z" />
              </svg>
            </div>
          </div>

          <div class="relative shrink-0">
            <div
              role="button"
              tabindex="0"
              class="grid h-7 w-6 place-items-center rounded-full text-ink-dim transition hover:bg-white/6 hover:text-ink sm:w-7"
              aria-label="播放模式"
              @click="emit('cycleMode')"
            >
              
              <svg v-if="playMode === 'order'" class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24">
                <path d="M4 12a6 6 0 0 1 6-6h9" />
                <path d="M16 3l3 3-3 3" />
                <path d="M20 12a6 6 0 0 1-6 6H5" />
                <path d="M8 21l-3-3 3-3" />
              </svg>
              <svg v-else-if="playMode === 'one'" class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24">
                <path d="M4 12a6 6 0 0 1 6-6h9" />
                <path d="M16 3l3 3-3 3" />
                <path d="M20 12a6 6 0 0 1-6 6H5" />
                <path d="M8 21l-3-3 3-3" />
                <text x="12" y="14.5" text-anchor="middle" font-size="7" fill="currentColor" stroke="none">1</text>
              </svg>
              <svg v-else-if="playMode === 'shuffle'" class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24">
                <path d="M3 6h4l10 12h4" />
                <path d="M18 15l3 3-3 3" />
                <path d="M3 18h4l3-3.5" />
                <path d="M14 9.5L17 6h4" />
                <path d="M18 3l3 3-3 3" />
              </svg>
            </div>
          </div>

          <Transition :css="false" @enter="popEnter" @leave="popLeave">
          <div
            v-if="showLyrics && !isMobile && !isAndroid && !desktopWallpaperEnabled"
            role="button"
            tabindex="0"
            class="grid h-7 w-6 place-items-center rounded-full transition sm:w-7"
            :class="immersive ? 'bg-white/12 text-ink' : 'text-ink-dim hover:bg-white/6 hover:text-ink'"
            aria-label="沉浸模式"
            title="沉浸模式"
            @click="emit('toggleImmersive')"
          >
            <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.8]" viewBox="0 0 24 24">
              <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />
            </svg>
          </div>
          </Transition>

            

          <div class="relative">
            <div
              role="button"
              tabindex="0"
              class="grid h-8 w-6 place-items-center rounded-full text-ink-dim transition hover:bg-white/6 hover:text-ink sm:w-8"
              aria-label="音量"
              @mouseenter="openVolume"
              @mouseleave="closeVolume"
            >
              <svg class="h-4 w-4 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24">
                <path d="M4 9v6h3l5 4V5L7 9H4z" />
                <path d="M16 8.5a5 5 0 0 1 0 7" />
                <path d="M18.5 6a8.5 8.5 0 0 1 0 12" />
              </svg>
            </div>

            <Transition name="control-popup">
              <div v-liquid-glass
                v-if="showVolume"
                class="control-popup absolute bottom-[calc(100%+30px)] left-1/2 z-20 w-[248px] rounded-xl border border-white/15 bg-white/10 px-3.5 py-3 shadow-[0_18px_40px_rgba(0,0,0,0.55)]"
                @mouseenter="openVolume"
                @mouseleave="closeVolume"
              >
                <div class="flex flex-col gap-2.5">
                  <label class="flex items-center gap-2">
                    <span class="w-8 shrink-0 text-[10px] text-ink-faint">音量</span>
                    <input
                      v-model.number="volume"
                      type="range"
                      min="0"
                      max="1"
                      step="0.01"
                      aria-label="音量"
                      class="h-1 flex-1 cursor-pointer appearance-none rounded-full bg-white/15 accent-[var(--accent)]"
                    />
                    <span class="w-9 shrink-0 text-right text-[10px] text-ink-dim">{{ Math.round(volume * 100) }}%</span>
                  </label>

                  <label class="flex items-center gap-2">
                    <span class="w-8 shrink-0 text-[10px] text-ink-faint">淡入</span>
                    <input
                      v-model.number="fadein"
                      type="range"
                      min="0"
                      max="2"
                      step="0.02"
                      aria-label="淡入时长"
                      class="h-1 flex-1 cursor-pointer appearance-none rounded-full bg-white/15 accent-[var(--accent)]"
                    />
                    <span class="w-9 shrink-0 text-right text-[10px] text-ink-dim">{{ fadein.toFixed(2) }}s</span>
                  </label>

                  <label class="flex items-center gap-2">
                    <span class="w-8 shrink-0 text-[10px] text-ink-faint">淡出</span>
                    <input
                      v-model.number="fadeout"
                      type="range"
                      min="0"
                      max="2"
                      step="0.02"
                      aria-label="淡出时长"
                      class="h-1 flex-1 cursor-pointer appearance-none rounded-full bg-white/15 accent-[var(--accent)]"
                    />
                    <span class="w-9 shrink-0 text-right text-[10px] text-ink-dim">{{ fadeout.toFixed(2) }}s</span>
                  </label>
                </div>
              </div>
            </Transition>
          </div>

          <div class="absolute inset-x-4 bottom-0.5 h-3.5 lg:inset-x-5 lg:bottom-3 lg:h-8">
            <span class="absolute inset-x-0 top-1/2 h-[2px] rounded-full bg-white/20 lg:hidden">
              <span class="block h-full rounded-full bg-white/85" :style="{ width: progress + '%' }"></span>
            </span>
            <canvas ref="canvas" aria-hidden="true" class="absolute inset-0 hidden h-full w-full lg:block"></canvas>
            <span
              v-if="climax > 0 && duration > 0"
              class="pointer-events-none absolute top-1/2 h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-[var(--accent)] shadow-[0_0_10px_var(--accent)]"
              :style="{ left: `${Math.min(100, (climax / duration) * 100)}%` }"
            ></span>
            <input
              type="range"
              min="0"
              max="1"
              step="0.001"
              :value="progress / 100"
              aria-label="播放进度"
              class="absolute inset-0 h-full w-full cursor-pointer appearance-none bg-transparent opacity-0"
              @input="emit('seek', Number(($event.target as HTMLInputElement).value))"
            />
          </div>
          <div class="absolute inset-x-6 bottom-0 hidden justify-between text-[9px] leading-none text-ink-faint lg:inset-x-7 lg:flex">
            <span>{{ formatTime(currentTime) }}</span>
            <span>{{ formatTime(duration) }}</span>
          </div>
        </LiquidGlass>
        <button v-liquid-glass v-if="showOrbitAnchors" type="button" class="player-side player-side-right liquid-glass"
          aria-label="环绕对象" title="环绕对象" @click="emit('openOrbitAnchors')">
          <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <circle cx="12" cy="12" r="3.2" />
            <ellipse cx="12" cy="12" rx="9" ry="4.2" />
            <circle cx="20.4" cy="12" r="1.4" fill="currentColor" stroke="none" />
          </svg>
        </button>
        <button v-liquid-glass v-if="showLyricStyles" type="button" class="player-side player-side-right liquid-glass"
          aria-label="歌词样式" title="歌词样式" @click="emit('openLyricStyles')">
          <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path d="M4 17 8 7l4 10M5.3 14h5.4M15 8h5m-5 4h5m-5 4h3" />
          </svg>
        </button>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.player-layout {
  --side-size: 28px;
  display: grid;
  grid-template-columns: var(--side-size) minmax(0, 1fr) var(--side-size);
  align-items: center;
  gap: 6px;
}
.player-console {
  grid-area: 1 / 2;
  min-width: 0;
  box-sizing: border-box;
}
.player-side {
  grid-row: 1;
  display: grid;
  width: var(--side-size);
  height: var(--side-size);
  padding: 0;
  place-items: center;
  border-radius: 50%;
  pointer-events: auto;
}
.player-side-left { grid-column: 1; }
.player-side-right { grid-column: 3; }
@media (max-width: 380px) {
  .player-layout { --side-size: 26px; }
  .player-console { gap: 3px; padding-inline: 6px; }
}
@media (min-width: 1024px) {
  .player-layout { --side-size: 36px; gap: 12px; }
}

.control-popup {
  transform: translateX(-50%);
  transform-origin: center bottom;
}

.control-popup-enter-active {
  transition: opacity 210ms ease-out, transform 240ms cubic-bezier(.22, 1, .36, 1);
}

.control-popup-leave-active {
  transition: opacity 150ms ease-in, transform 150ms ease-in;
}

.control-popup-enter-from,
.control-popup-leave-to {
  opacity: 0;
  transform: translate(-50%, 8px) scale(.96);
}

@media (prefers-reduced-motion: reduce) {
  .control-popup-enter-active,
  .control-popup-leave-active {
    transition: none;
  }
}
</style>
