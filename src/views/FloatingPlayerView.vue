<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  closeFloatingPlayer, FLOATING_COLLAPSED, FLOATING_EXPANDED, FLOATING_QUEUE_HEIGHT,
  floatingChannelName, resizeFloatingPlayerRaw,
  type FloatingIncoming, type FloatingOutgoing, type FloatingState,
} from '../lib/floatingPlayer';

const state = ref<FloatingState>({
  title: '', artist: '', cover: '', playing: false,
  progress: 0, duration: 0, lyric: '', nextLyric: '', queueTracks: [], liked: false, mode: 'order',
});
const expanded = ref(false);
const pinned = ref(localStorage.getItem('modo.floatingPinned') !== '0');
const queueOpen = ref(false);
const search = ref('');
const shell = ref<HTMLElement>();
let channel: BroadcastChannel | undefined;
let hoverTimer: number | undefined;
let resizing = false;
let unmounted = false;
let windowSize = FLOATING_COLLAPSED;
const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const targetSize = computed(() => {
  if (!expanded.value) return FLOATING_COLLAPSED;
  return {
    width: FLOATING_EXPANDED.width,
    height: FLOATING_EXPANDED.height + (queueOpen.value ? FLOATING_QUEUE_HEIGHT + 6 : 0),
  };
});

const progress = computed(() => Math.max(0, Math.min(100, state.value.progress)));
const playLabel = computed(() => state.value.playing ? '暂停' : '播放');
const filteredQueue = computed(() => {
  const keyword = search.value.trim().toLowerCase();
  return state.value.queueTracks
    .map((track, index) => ({ track, index }))
    .filter(({ track }) => track.title.toLowerCase().includes(keyword) || track.artist.toLowerCase().includes(keyword));
});

function timeLabel(seconds: number): string {
  const total = Number.isFinite(seconds) ? Math.max(0, Math.floor(seconds)) : 0;
  return Math.floor(total / 60) + ':' + String(total % 60).padStart(2, '0');
}

function command(action: Extract<FloatingOutgoing, { type: 'command' }>['action'], value?: number): void {
  channel?.postMessage({
    type: 'command', action, ...(action === 'play-index' ? { index: value } : { ratio: value }),
  } satisfies FloatingOutgoing);
}

function startDrag(event: PointerEvent): void {
  if (event.button !== 0 || (event.target as Element).closest('button, input')) return;
  void getCurrentWindow().startDragging();
}

function collapse(): void {
  window.clearTimeout(hoverTimer);
  queueOpen.value = false;
  search.value = '';
  expanded.value = false;
}

function enterIsland(event: PointerEvent): void {
  window.clearTimeout(hoverTimer);
  if (event.pointerType === 'touch') return;
  hoverTimer = window.setTimeout(() => { expanded.value = true; }, 120);
}

function leaveIsland(): void {
  window.clearTimeout(hoverTimer);
  hoverTimer = window.setTimeout(collapse, 240);
}

function focusIsland(event: FocusEvent): void {
  if (event.target !== shell.value || !shell.value?.matches(':focus-visible')) return;
  window.clearTimeout(hoverTimer);
  expanded.value = true;
}

function blurIsland(event: FocusEvent): void {
  if (event.relatedTarget instanceof Node && shell.value?.contains(event.relatedTarget)) return;
  if (!shell.value?.matches(':hover')) leaveIsland();
}

async function togglePin(): Promise<void> {
  const next = !pinned.value;
  try {
    await getCurrentWindow().setAlwaysOnTop(next);
    pinned.value = next;
    localStorage.setItem('modo.floatingPinned', next ? '1' : '0');
  } catch {
    // Keep the button in the last applied state if the host rejects the change.
  }
}

function toggleQueue(): void {
  queueOpen.value = !queueOpen.value;
  if (!queueOpen.value) search.value = '';
}

watch(targetSize, async () => {
  if (resizing) return;
  resizing = true;
  try {
    let destination = targetSize.value;
    let origin = windowSize;
    let startedAt = performance.now();
    while (!unmounted && (windowSize.width !== targetSize.value.width || windowSize.height !== targetSize.value.height)) {
      const now = await new Promise<number>(resolve => requestAnimationFrame(resolve));
      if (unmounted) break;
      const target = targetSize.value;
      if (target.width !== destination.width || target.height !== destination.height) {
        destination = target;
        origin = windowSize;
        startedAt = now;
      }
      const time = reduceMotion.matches ? 1 : Math.min(1, Math.max(0, (now - startedAt) / 230));
      const eased = 1 - (1 - time) ** 3;
      const width = Math.round(origin.width + (destination.width - origin.width) * eased);
      const height = Math.round(origin.height + (destination.height - origin.height) * eased);
      if (width === windowSize.width && height === windowSize.height) continue;
      await resizeFloatingPlayerRaw(width, height);
      windowSize = { width, height };
    }
  } catch {
    expanded.value = windowSize.width === FLOATING_EXPANDED.width;
    queueOpen.value = windowSize.height > FLOATING_EXPANDED.height;
  } finally {
    resizing = false;
  }
});

function seek(event: Event): void {
  command('seek', Number((event.target as HTMLInputElement).value) / 100);
}

async function close(): Promise<void> {
  command('close');
  await closeFloatingPlayer().catch(() => {});
}

onMounted(() => {
  document.documentElement.style.background = 'transparent';
  document.body.style.background = 'transparent';
  document.body.style.margin = '0';
  document.body.style.overflow = 'hidden';
  channel = new BroadcastChannel(floatingChannelName);
  channel.onmessage = ({ data }: MessageEvent<FloatingIncoming>) => {
    if (data.type === 'state') state.value = data.state;
  };
  if (!pinned.value) void getCurrentWindow().setAlwaysOnTop(false).catch(() => {});
  channel.postMessage({ type: 'ready' } satisfies FloatingOutgoing);
});
onBeforeUnmount(() => {
  unmounted = true;
  window.clearTimeout(hoverTimer);
  channel?.close();
});

const backgrounds = ['深色', '封面渐变', '透明'] as const;
const savedBackground = Number(localStorage.getItem('modo.floatingBackground'));
const backgroundMode = ref(backgrounds[savedBackground] ? savedBackground : 0);
const backgroundLabel = computed(() => '切换为' + backgrounds[(backgroundMode.value + 1) % backgrounds.length]);
const coverColors = ref<string[]>([]);
const islandStyle = computed(() => ({
  '--expanded-height': FLOATING_EXPANDED.height + 'px',
  '--fluid-first': coverColors.value[0] ?? '#34304c',
  '--fluid-second': coverColors.value[1] ?? '#233454',
  '--fluid-third': coverColors.value[2] ?? '#46334a',
}));

function cycleBackground(): void {
  backgroundMode.value = (backgroundMode.value + 1) % backgrounds.length;
  localStorage.setItem('modo.floatingBackground', String(backgroundMode.value));
}

watch(() => state.value.cover, (source, _, cleanup) => {
  coverColors.value = [];
  if (!source) return;
  const image = new Image();
  image.crossOrigin = 'anonymous';
  cleanup(() => { image.onload = null; });
  image.onload = () => {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 24;
    const ink = canvas.getContext('2d');
    if (!ink) return;
    try {
      ink.drawImage(image, 0, 0, 24, 24);
      const pixels = ink.getImageData(0, 0, 24, 24).data;
      const colors = new Map<string, number>();
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i + 3] < 128) continue;
        const rgb = [pixels[i], pixels[i + 1], pixels[i + 2]];
        if (Math.max(...rgb) < 30 || Math.min(...rgb) > 225) continue;
        const color = rgb.map(component => Math.round(component / 64) * 40).join(' ');
        colors.set(color, (colors.get(color) ?? 0) + 1);
      }
      coverColors.value = [...colors.entries()].sort((a, b) => b[1] - a[1])
        .slice(0, 3).map(([color]) => 'rgb(' + color + ')');
    } catch {
      // Use the default palette if the cover blocks pixel access.
    }
  };
  image.src = source;
}, { immediate: true });
</script>

<template>
  <main ref="shell" class="island-shell" tabindex="0"
    :class="{ 'cover-controls': coverColors.length > 0, 'cover-theme': backgroundMode === 1, 'glass-theme': backgroundMode === 2 }"
    :style="islandStyle"
    @pointerenter="enterIsland" @pointerleave="leaveIsland"
    @focusin="focusIsland" @focusout="blurIsland" @keydown.esc="collapse">
    <section class="island" :class="{ expanded }" aria-label="悬浮播放器">
      <header class="island-header" @pointerdown="startDrag">
        <div class="artwork" aria-hidden="true">
          <img v-if="state.cover" :src="state.cover" alt="" draggable="false" />
          <span v-else>♫</span>
        </div>
        <div class="track">
          <div :title="state.title" class="track-title">{{ state.title || '未在播放' }}</div>
          <div :title="state.artist" class="track-artist">{{ state.artist || 'MODO' }}</div>
        </div>
        <div class="wave" :class="{ playing: state.playing }" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
        <div class="transport">
          <button class="icon-button" type="button" aria-label="上一首" title="上一首" @click="command('prev')">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 5v14M20 5l-11 7 11 7z" /></svg>
          </button>
          <button class="icon-button primary" type="button" :aria-label="playLabel" :title="playLabel" @click="command('toggle')">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="state.playing ? 'M9 5v14m6-14v14' : 'm9 5 11 7-11 7Z'" /></svg>
          </button>
          <button class="icon-button" type="button" aria-label="下一首" title="下一首" @click="command('next')">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 5v14M4 5l11 7-11 7z" /></svg>
          </button>
        </div>
      </header>
      <svg v-if="!expanded" class="capsule-progress" role="progressbar" aria-label="播放进度"
        :aria-valuenow="Math.round(progress)">
        <rect class="progress-track" x="1" y="1" rx="24" />
        <rect class="progress-stroke" x="1" y="1" rx="24" pathLength="100" stroke-dasharray="100 100"
          :style="{ strokeDashoffset: 100 - progress, opacity: progress > 0 ? 1 : 0 }" />
      </svg>

      <Transition name="island-details">
        <div v-if="expanded" class="island-details">
          <div class="lyrics" @pointerdown="startDrag">
            <p>{{ state.lyric || (state.playing ? '♪' : '—') }}</p>
            <p>{{ state.nextLyric }}</p>
          </div>
          <div class="timeline">
            <span>{{ timeLabel(state.duration * progress / 100) }}</span>
            <input type="range" aria-label="播放进度" min="0" max="100" step="0.1" :value="progress"
              :disabled="!state.duration" :style="{ '--progress': progress + '%' }" @change="seek" />
            <span>{{ timeLabel(state.duration) }}</span>
          </div>
          <footer class="controls">
            <button class="icon-button" type="button" :aria-label="state.liked ? '取消喜欢' : '喜欢'" :title="state.liked ? '取消喜欢' : '喜欢'"
              :aria-pressed="state.liked" @click="command('like')">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 20s-7-4.4-7-9.3A3.7 3.7 0 0 1 12 8a3.7 3.7 0 0 1 7 2.7C19 15.6 12 20 12 20z" /></svg>
            </button>
            <button class="icon-button" type="button" :aria-label="pinned ? '取消置顶' : '置顶'" :title="pinned ? '取消置顶' : '置顶'"
              :aria-pressed="pinned" @click="togglePin">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6l-1 5 3 3v2H7v-2l3-3-1-5zM12 14v6" /></svg>
            </button>
            <button class="icon-button" type="button" :aria-label="backgroundLabel" :title="backgroundLabel" @click="cycleBackground">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3C9 7 5 11 5 15a7 7 0 0 0 14 0c0-4-4-8-7-12ZM8 15a4 4 0 0 0 4 4" /></svg>
            </button>
            <button class="icon-button" type="button" aria-label="播放队列" title="播放队列" :aria-expanded="queueOpen" @click="toggleQueue">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 11h16M4 16h8m4 0h4" /></svg>
            </button>
            <button class="icon-button" type="button" aria-label="关闭悬浮播放器" title="关闭" @click="close">
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m7 7 10 10m0-10L7 17" /></svg>
            </button>
          </footer>
        </div>
      </Transition>
    </section>

    <section v-if="queueOpen" class="queue" aria-label="播放队列" :style="{ height: FLOATING_QUEUE_HEIGHT + 'px' }">
      <input v-model="search" type="search" aria-label="搜索播放队列" placeholder="搜索播放队列" />
      <ul v-if="filteredQueue.length">
        <li v-for="row in filteredQueue" :key="row.track.key + ':' + row.index">
          <button type="button" :aria-current="row.index === state.queueIndex ? 'true' : undefined"
            @click="command('play-index', row.index)">
            <span class="queue-number">{{ row.index + 1 }}</span>
            <span class="queue-title">{{ row.track.title }}</span>
            <span class="queue-artist">{{ row.track.artist }}</span>
          </button>
        </li>
      </ul>
      <p v-else>{{ state.queueTracks.length ? '没有匹配的歌曲' : '播放队列为空' }}</p>
    </section>
  </main>
</template>

<style scoped>
.island-shell {
  --accent: #addec8;
  --accent-hover: #c9eedc;
  --accent-ink: #173126;
  box-sizing: border-box;
  min-height: 100vh;
  display: grid;
  align-content: start;
  gap: 6px;
  padding: 5px;
  color: #f3f3f4;
  font: 13px/1.25 system-ui, sans-serif;
  user-select: none;
}
.island-shell.cover-controls {
  --accent: color-mix(in srgb, var(--fluid-first) 52%, white);
  --accent-hover: color-mix(in srgb, var(--accent) 76%, white);
  --accent-ink: color-mix(in srgb, var(--fluid-first) 25%, #101114);
  --tinted-control: color-mix(in srgb, var(--accent) 16%, transparent);
}
.island, .queue {
  box-sizing: border-box;
  min-width: 0;
  border: 1px solid #ffffff20;
  background: #141518;
  box-shadow: 0 2px 5px #0005;
}
.island-shell:focus-visible { outline: none; }
.island-shell:focus-visible .island { border-color: var(--accent); }
.island {
  position: relative;
  isolation: isolate;
  overflow: hidden;
  height: calc(min(var(--expanded-height), 100vh) - 10px);
  border-radius: 26px;
  background: linear-gradient(125deg, #202126, #101114 72%);
  transition: border-radius 160ms ease;
}
.island.expanded { border-radius: 22px; }
.glass-theme :is(.island, .queue) { background: #12131895; }
.cover-theme :is(.island, .queue) {
  background: linear-gradient(#10111455, #10111455),
    radial-gradient(ellipse at 6% 0%, var(--fluid-first), transparent 64%),
    radial-gradient(ellipse at 95% 0%, var(--fluid-second), transparent 77%),
    radial-gradient(ellipse at 45% 100%, var(--fluid-third), #15151c);
}
.island-header {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: 6px;
  max-width: 270px;
  margin-inline: auto;
  height: 50px;
  padding: 0 9px;
}
.transport { display: flex; align-items: center; gap: 2px; }
.capsule-progress {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}
.capsule-progress rect {
  width: calc(100% - 2px);
  height: calc(100% - 2px);
  fill: none;
  stroke-width: 2;
}
.progress-track { stroke: #ffffff20; }
.progress-stroke {
  stroke: var(--accent);
  stroke-linecap: round;
  transition: stroke-dashoffset 250ms linear;
}
.artwork {
  display: grid;
  place-items: center;
  overflow: hidden;
  flex: none;
  width: 34px;
  height: 34px;
  border-radius: 50%;
  background: #ffffff13;
  color: var(--accent);
}
.artwork img { width: 100%; height: 100%; object-fit: cover; }
.track { flex: 1; min-width: 0; padding-inline: 3px; }
.track-title, .track-artist, .lyrics p, .queue-title, .queue-artist {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.track-title { font-weight: 650; }
.track-artist { margin-top: 2px; font-size: 11px; color: #ffffffa3; }
.wave { display: flex; align-items: center; flex: none; gap: 2px; height: 16px; margin-inline: 2px; color: var(--accent); }
.wave i { width: 2px; height: 5px; border-radius: 2px; background: currentColor; opacity: .5; }
.wave.playing i { height: 13px; opacity: 1; animation: wave 700ms ease-in-out infinite alternate; }
.wave i:nth-child(2) { animation-delay: -460ms; }
.wave i:nth-child(3) { animation-delay: -260ms; }
.wave i:nth-child(4) { animation-delay: -560ms; }
@keyframes wave { from { transform: scaleY(.3); } to { transform: scaleY(1); } }
.icon-button {
  display: grid;
  place-items: center;
  flex: none;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: #ffffffbd;
  cursor: pointer;
}
.icon-button:hover, .icon-button[aria-expanded="true"], .icon-button[aria-pressed="true"] { background: #ffffff16; color: #fff; }
.icon-button[aria-pressed="true"] { color: var(--accent); }
.icon-button svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
.cover-controls .icon-button:not(.primary) { color: var(--accent); }
.cover-controls .icon-button:not(.primary):is(:hover, [aria-expanded="true"], [aria-pressed="true"]) {
  background: var(--tinted-control);
  color: var(--accent-hover);
}
.icon-button.primary { background: var(--accent); color: var(--accent-ink); }
.icon-button.primary:hover { background: var(--accent-hover); }
.icon-button:focus-visible, .queue button:focus-visible, input:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
.island-details { padding: 1px 13px 9px; }
.island-details-enter-active, .island-details-leave-active {
  transition: opacity 170ms ease, transform 190ms ease;
}
.island-details-enter-from, .island-details-leave-to { opacity: 0; transform: translateY(-6px); }
.island-details-leave-active { pointer-events: none; }
.lyrics { min-width: 0; padding-block: 4px 5px; }
.lyrics p { height: 19px; margin: 0; font-weight: 550; line-height: 19px; }
.lyrics p + p { font-size: 11px; font-weight: 400; color: #ffffff90; }
.timeline { display: flex; align-items: center; gap: 8px; height: 22px; color: #ffffffa3; font-size: 10px; font-variant-numeric: tabular-nums; }
.timeline input {
  appearance: none;
  flex: 1;
  min-width: 0;
  height: 4px;
  margin: 0;
  border-radius: 10px;
  background: linear-gradient(90deg, var(--accent) var(--progress), #ffffff2c var(--progress));
  cursor: pointer;
}
.timeline input::-webkit-slider-thumb { appearance: none; width: 10px; height: 10px; border-radius: 50%; background: #f4fff9; }
.controls { display: flex; align-items: center; justify-content: space-between; height: 32px; }
.queue { display: flex; flex-direction: column; gap: 4px; overflow: hidden; border-radius: 18px; padding: 8px; }
.queue input { box-sizing: border-box; width: 100%; padding: 5px 9px; border: 0; border-radius: 7px; color: inherit; background: #ffffff12; font: inherit; }
.queue ul { overflow-y: auto; margin: 0; padding: 0; list-style: none; scrollbar-width: thin; }
.queue button { display: flex; align-items: center; gap: 7px; width: 100%; padding: 6px; border: 0; border-radius: 6px; color: inherit; background: transparent; font: inherit; text-align: left; cursor: pointer; }
.queue button:hover, .queue button[aria-current="true"] { background: #ffffff17; }
.cover-controls .queue :is(input, button:hover, button[aria-current="true"]) { background: var(--tinted-control); }
.queue button[aria-current="true"] .queue-title { color: var(--accent); }
.queue-number { flex: none; width: 23px; color: #ffffff84; font-variant-numeric: tabular-nums; }
.queue-title { flex: 1; min-width: 0; }
.queue-artist { max-width: 35%; font-size: 11px; color: #ffffff9c; }
.queue p { margin: 8px; color: #ffffffa3; }
@media (prefers-reduced-motion: reduce) {
  .island, .progress-stroke, .island-details-enter-active, .island-details-leave-active { transition: none; }
  .wave.playing i { animation: none; }
}
</style>

