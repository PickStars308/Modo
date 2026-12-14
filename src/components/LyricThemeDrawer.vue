<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import SideDrawer from './SideDrawer.vue';
import LyricGlowPalette from './LyricGlowPalette.vue';
import RailNightCanvas from './RailNightCanvas.vue';
import LyricsStarVortexTheme from './LyricsStarVortexTheme.vue';
import {
  BACKGROUND_TRANSITIONS, randomBackgroundTransition, backgroundTransition,
  FLOW_LYRIC_STYLES, flowLyricStyle, setFlowLyricStyle,
  LYRIC_THEMES, lyricTheme, setLyricTheme, customBackground, customBackgroundApplied, setCustomBackgroundApplied, customBackgroundEnabled, customBackgroundImage, setCustomBackgroundImage, customBackgroundInterval, setCustomBackgroundInterval, saveCustomBackground,
  getLyricGlow, setLyricGlow, setCustomBackgroundEnabled,
  ORBIT_ANCHORS, orbitAnchor, setOrbitAnchor,
} from '../lib/lyricTheme';

const thumbnails: Record<string, string> = {
  wisteria: 'ztcl.png',
  ripple: 'yyhx.png',
  flight: 'cx.png',
  ink: 'moran.png',
  book: 'shuye.png',
  backlight: 'liuguang.png',
  nightmarket: 'yzys.png',
  christmas: 'hr.png',
  geometry: 'jihe.png',
  starfield: 'ddr.png',
  blob: 'ys.png',
  'cover-scan': '3dfm.png',
  'retro-future': 'wl.png',
  'code-rain': 'dmy.png',
  'sword-lake': 'jh.png',
  'neon-terminal': 'zd.png',
  'snow-writing': 'lxcw.png',
  'arc-weld': 'dhh.png',
  contour: 'bx.png',
};
const backgroundTypes: Record<string, string> = {
  jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', webp: 'image/webp', gif: 'image/gif',
  mp4: 'video/mp4', webm: 'video/webm', mov: 'video/quicktime',
};
const thumbnail = (id: string) => import.meta.env.BASE_URL + (thumbnails[id] ?? 'sl.png');
const props = defineProps<{ open: boolean; lyricStyles?: boolean; orbitAnchors?: boolean; showBackgroundLoading?: () => () => void }>();
const activeThemeName = computed(() => LYRIC_THEMES.find(item => item.id === lyricTheme.value)?.name ?? '');
const glow = computed(() => getLyricGlow(lyricTheme.value));
const showGlowControls = computed(() => !['nightmarket', 'book', 'ink', 'arc-weld'].includes(lyricTheme.value));
const showPalette = computed(() => showGlowControls.value && glow.value.enabled && glow.value.mode === 'custom');
const pendingVideo = ref<string[]>();
const pendingImages = ref<string[]>();
const savedSources = computed(() => customBackground.value?.sources ?? []);
const savedVideo = computed(() => savedSources.value[0]?.startsWith('data:video/') ?? false);
const imageMode = ref(true);
const slideshow = ref(true);
const selectedImage = ref<number>();
const pendingBackgroundSources = computed(() => imageMode.value ? pendingImages.value : pendingVideo.value);
const backgroundSources = computed(() => pendingBackgroundSources.value
  ?? (imageMode.value !== savedVideo.value ? savedSources.value : []));
const imageToApply = computed(() => imageMode.value && !slideshow.value ? selectedImage.value : null);
const viewingAppliedBackground = computed(() => customBackgroundApplied.value && backgroundSources.value.length > 0
  && !pendingBackgroundSources.value && imageToApply.value === customBackgroundImage.value);
const canApplyBackground = computed(() => backgroundSources.value.length > 0
  && (imageToApply.value === null || backgroundSources.value[imageToApply.value ?? -1] !== undefined));
const videoBackground = computed(() => !imageMode.value ? backgroundSources.value[0] : undefined);
function discardPendingBackground(): void {
  if (imageMode.value) pendingImages.value = undefined;
  else pendingVideo.value = undefined;
  selectedImage.value = customBackgroundImage.value ?? undefined;
}

const backgroundEnabled = customBackgroundEnabled;
const backgroundPanelOpen = ref(false);
const videoInput = ref<HTMLInputElement>();
const imageInput = ref<HTMLInputElement>();
const showSidePanel = computed(() => backgroundPanelOpen.value || showPalette.value);
watch([() => props.open, backgroundEnabled], ([open, enabled]) => {
  backgroundPanelOpen.value = open && enabled && !props.lyricStyles && !props.orbitAnchors;
}, { immediate: true });

function toggleBackground(): void {
  setCustomBackgroundEnabled(!backgroundEnabled.value);
}

const backgroundBusy = ref(false);
watch(customBackground, (_, previous) => {
  if (previous || backgroundBusy.value || !savedSources.value.length) return;
  imageMode.value = !savedVideo.value;
  slideshow.value = customBackgroundImage.value === null;
  selectedImage.value = customBackgroundImage.value ?? undefined;
}, { immediate: true });

const themeList = ref<HTMLElement>();
const scrollKey = 'modo.spaceThemeScroll';
const [savedLeft, savedTop] = (localStorage.getItem(scrollKey) ?? '').split(',').map(Number);
let scrollLeft = Math.max(0, savedLeft || 0);
let scrollTop = Math.max(0, savedTop || 0);

watch(themeList, list => {
  if (list) list.scrollTo({ left: scrollLeft, top: scrollTop, behavior: 'instant' });
}, { flush: 'post' });

function rememberThemeScroll(event: Event): void {
  const list = event.currentTarget as HTMLElement;
  const left = list.scrollWidth > list.clientWidth ? list.scrollLeft : scrollLeft;
  const top = list.scrollHeight > list.clientHeight ? list.scrollTop : scrollTop;
  if (left === scrollLeft && top === scrollTop) return;
  scrollLeft = left;
  scrollTop = top;
  localStorage.setItem(scrollKey, `${scrollLeft},${scrollTop}`);
}

const emit = defineEmits<{ close: []; backgroundError: [message: string] }>();

function chooseTheme(id: string): void {
  setLyricTheme(id);
}

function readBackgroundFile(file: File, mime: string): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = reader.onabort = () => reject(new Error('无法读取所选文件'));
    reader.onload = () => {
      if (typeof reader.result === 'string') resolve(reader.result);
      else reject(new Error('无法读取所选文件'));
    };
    reader.readAsDataURL(file.slice(0, file.size, mime));
  });
}

async function onCustomFile(event: Event, kind: 'video' | 'image'): Promise<void> {
  const input = event.target as HTMLInputElement;
  const files = Array.from(input.files ?? []);
  input.value = '';
  if (!files.length || backgroundBusy.value) return;
  const uploads = files.map(file => ({
    file,
    mime: backgroundTypes[file.name.split('.').pop()?.toLowerCase() ?? ''],
  }));
  if (uploads.some(({ file, mime }) => !mime?.startsWith(kind + '/') || !file.size)
    || (kind === 'video' && uploads.length !== 1)) {
    emit('backgroundError', kind === 'video' ? '请选择一个视频。' : '请选择一张或多张图片。');
    return;
  }

  backgroundBusy.value = true;
  const dismissLoading = props.showBackgroundLoading?.();
  try {
    const sources = await Promise.all(uploads.map(({ file, mime }) => readBackgroundFile(file, mime)));
    if (kind === 'image') {
      pendingImages.value = sources;
      selectedImage.value = undefined;
    } else {
      pendingVideo.value = sources;
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : typeof error === 'string' ? error : '';
    const reason = message.replace(/^(?:Binding call failed:\s*|Bound method returned an error:\s*)+/i, '').trim();
    emit('backgroundError', reason ? `背景读取失败（${reason}）` : '背景读取失败，请重试。');
  } finally {
    backgroundBusy.value = false;
    dismissLoading?.();
  }
}

async function applyBackground(): Promise<void> {
  if (backgroundBusy.value || !canApplyBackground.value) return;
  if (viewingAppliedBackground.value) {
    setCustomBackgroundApplied(false);
    return;
  }

  backgroundBusy.value = true;
  const dismissLoading = props.showBackgroundLoading?.();
  try {
    const image = imageToApply.value ?? null;
    if (pendingBackgroundSources.value) {
      const previousSources = savedSources.value;
      const previousWasVideo = savedVideo.value;
      await saveCustomBackground(pendingBackgroundSources.value);
      if (previousSources.length && imageMode.value === previousWasVideo) {
        if (previousWasVideo) pendingVideo.value ??= previousSources;
        else pendingImages.value ??= previousSources;
      }
    }
    setCustomBackgroundImage(image);
    setCustomBackgroundApplied(true);
    discardPendingBackground();
  } catch (error) {
    const message = error instanceof Error ? error.message : typeof error === 'string' ? error : '';
    const reason = message.replace(/^(?:Binding call failed:\s*|Bound method returned an error:\s*)+/i, '').trim();
    emit('backgroundError', reason ? `背景应用失败（${reason}）` : '背景应用失败，请重试。');
  } finally {
    backgroundBusy.value = false;
    dismissLoading?.();
  }
}

function updateBackgroundInterval(event: Event): void {
  const input = event.currentTarget as HTMLInputElement;
  setCustomBackgroundInterval(input.valueAsNumber);
  input.value = String(customBackgroundInterval.value);
}

</script>

<template>
  <SideDrawer :open="open" :expanded="backgroundPanelOpen" :wide="!orbitAnchors && !lyricStyles"
    :no-scroll="!orbitAnchors && !lyricStyles" :title="orbitAnchors ? '环绕对象' : lyricStyles ? '歌词样式' : '空间模式'"
    @close="emit('close')">
    <input ref="videoInput" type="file" accept=".mp4,.webm,.mov" class="hidden"
      @change="onCustomFile($event, 'video')" />
    <input ref="imageInput" type="file" accept=".jpg,.jpeg,.png,.webp,.gif" multiple class="hidden"
      @change="onCustomFile($event, 'image')" />
    <div v-if="orbitAnchors" class="grid gap-2">
      <button v-for="item in ORBIT_ANCHORS" :key="item.id" type="button" class="theme-card !px-3 !py-2.5 text-sm"
        :aria-pressed="orbitAnchor === item.id" @click="setOrbitAnchor(item.id)">
        <span class="flex items-center justify-between">{{ item.name }}<span v-if="orbitAnchor === item.id"
            aria-hidden="true">✓</span></span>
      </button>
    </div>
    <div v-else-if="lyricStyles" class="grid gap-2">
      <button v-for="item in FLOW_LYRIC_STYLES" :key="item.id" type="button" class="theme-card !px-3 !py-2.5 text-sm"
        :aria-pressed="flowLyricStyle === item.id" @click="setFlowLyricStyle(item.id)">
        <span class="flex items-center justify-between">{{ item.name }}<span v-if="flowLyricStyle === item.id"
            aria-hidden="true">✓</span></span>
      </button>
    </div>
    <div v-else class="theme-layout" :class="{ 'theme-layout-with-side-panel': showSidePanel }">
      <div ref="themeList" class="theme-list" @scroll.passive="rememberThemeScroll">
        <div v-for="item in LYRIC_THEMES" :key="item.id" role="button" tabindex="0" class="theme-card"
          :aria-pressed="lyricTheme === item.id" @click="chooseTheme(item.id)"
          @keydown.enter.prevent="chooseTheme(item.id)" @keydown.space.prevent="chooseTheme(item.id)">
          <RailNightCanvas v-if="item.id === 'rail'" class="theme-preview" preview />
          <LyricsStarVortexTheme v-else-if="item.id === 'star-vortex'" class="theme-preview" preview />
          <img v-else class="theme-preview" :src="thumbnail(item.id)" alt="" />
          <span class="theme-caption">
            <span>{{ item.name }}</span>
            <span v-if="lyricTheme === item.id" class="selected-mark" aria-hidden="true">✓</span>
          </span>
        </div>
      </div>

      <div
        class="theme-settings min-h-0 min-w-0 overflow-y-auto overscroll-contain rounded-xl border border-white/10 bg-white/5 p-2.5">
        <p class="m-0 mb-2 text-[11px] tracking-[0.18em] text-ink-faint">{{ activeThemeName }} · 设置</p>

        <button v-if="showGlowControls" type="button" class="glow-control mb-2.5" role="switch"
          :aria-checked="glow.enabled" @click="setLyricGlow({ enabled: !glow.enabled })">
          <span>歌词外发光</span>
          <span class="switch-track" aria-hidden="true"><span></span></span>
        </button>

        <div v-if="showGlowControls && glow.enabled" class="mb-2.5 grid gap-2 text-[11px] text-ink-dim">
          <button type="button" class="glow-control" role="switch" aria-label="逐字发光" :aria-checked="glow.perCharacter"
            @click="setLyricGlow({ perCharacter: !glow.perCharacter })">
            <span>{{ glow.perCharacter ? '逐字发光' : '整句发光' }}</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
          <button type="button" class="glow-control" role="switch" :aria-checked="glow.mode === 'cover'"
            @click="setLyricGlow({ mode: glow.mode === 'cover' ? 'custom' : 'cover' })">
            <span>跟随封面</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
        </div>

        <div class="mt-3 grid gap-1.5 border-t border-white/10 pt-2">
          <button type="button" class="glow-control" role="switch" :aria-checked="backgroundEnabled"
            :disabled="backgroundBusy" @click="toggleBackground">
            <span>自定义背景</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
          <button v-if="backgroundEnabled" type="button" class="glow-control" role="switch" :aria-checked="imageMode"
            :disabled="backgroundBusy" @click="imageMode = !imageMode; backgroundPanelOpen = true">
            <span>图片模式</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
          <button v-if="backgroundEnabled && imageMode" type="button" class="glow-control" role="switch"
            :aria-checked="slideshow" :disabled="backgroundBusy" @click="slideshow = !slideshow">
            <span>连播</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
          <label v-if="backgroundEnabled && imageMode && slideshow"
            class="flex items-center justify-between gap-2 text-xs text-ink">
            <span>轮播间隔</span>
            <span class="flex items-center gap-1">
              <input type="number" min="1" max="3600" step="1"
                class="w-14 rounded-md border border-white/15 bg-black/25 px-1.5 py-1 text-ink"
                :value="customBackgroundInterval" @change="updateBackgroundInterval" />
              <span>秒</span>
            </span>
          </label>
          <button v-if="backgroundEnabled && imageMode && slideshow" type="button" class="glow-control" role="switch"
            :aria-checked="randomBackgroundTransition"
            @click="randomBackgroundTransition = !randomBackgroundTransition; backgroundPanelOpen = true">
            <span>随机动画</span>
            <span class="switch-track" aria-hidden="true"><span></span></span>
          </button>
          <fieldset v-if="backgroundEnabled && imageMode && slideshow && !randomBackgroundTransition"
            class="m-0 grid min-w-0 grid-cols-2 gap-1.5 border-0 p-0">
            <legend class="mb-1.5 text-xs font-medium text-ink">切换动画</legend>
            <label v-for="option in BACKGROUND_TRANSITIONS" :key="option.id"
              class="theme-card flex cursor-pointer items-center gap-1.5 !px-2 text-xs"
              :class="{ 'border-white/50 bg-white/8': backgroundTransition === option.id }">
              <input v-model="backgroundTransition" type="radio" name="background-transition" :value="option.id"
                class="m-0 accent-white" />
              <span>{{ option.name }}</span>
            </label>
          </fieldset>
          <button v-if="backgroundEnabled && !backgroundPanelOpen" type="button" class="theme-card !px-2 text-xs"
            @click="backgroundPanelOpen = true">素材管理</button>
        </div>
      </div>

      <Transition name="palette">
        <div v-if="showSidePanel" class="palette-panel">
          <section v-if="backgroundPanelOpen"
            class="flex min-h-0 min-w-0 flex-col rounded-xl border border-white/10 bg-white/5 p-2.5"
            :aria-label="imageMode ? '图片管理' : '视频管理'">
            <div class="mb-2 flex shrink-0 items-center justify-between gap-1">
              <h3 class="m-0 text-xs font-medium text-ink">{{ imageMode ? '图片管理' : '视频管理' }}</h3>
              <button type="button" class="theme-card grid h-8 w-8 place-items-center"
                :aria-label="imageMode ? '上传图片' : '上传视频'" :title="imageMode ? '上传图片' : '上传视频'"
                :disabled="backgroundBusy" @click="(imageMode ? imageInput : videoInput)?.click()">
                <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7"
                  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M12 16V4m-4 4 4-4 4 4M4 16v3a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-3" />
                </svg>
              </button>
            </div>
            <div class="grid min-h-0 flex-1 content-start gap-2 overflow-y-auto overscroll-contain">

              <div v-if="!imageMode" class="relative">
                <video v-if="videoBackground" :key="videoBackground" :src="videoBackground"
                  class="block aspect-video min-h-32 w-full rounded-lg bg-black object-contain" aria-label="视频背景预览"
                  controls muted playsinline preload="metadata" />
                <button v-else type="button"
                  class="theme-card grid min-h-32 w-full content-center justify-items-center gap-2 border-dashed !text-center"
                  :disabled="backgroundBusy" @click="videoInput?.click()">
                  <svg class="h-5 w-5 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.5"
                    aria-hidden="true">
                    <rect x="3" y="5" width="18" height="14" rx="3" />
                    <path d="m10 9 5 3-5 3z" />
                  </svg>
                  <span class="text-xs">上传视频</span>
                  <span class="text-[10px] text-ink-faint">MP4 · WebM · MOV</span>
                </button>
              </div>
              <p v-if="imageMode && !backgroundSources.length" class="m-0 text-xs text-ink-dim">暂无图片</p>
              <p v-else-if="imageMode && !slideshow" class="m-0 text-xs text-ink-dim">选择一张图片后应用</p>
              <ol v-if="imageMode && backgroundSources.length" class="m-0 grid list-none gap-2 p-0" aria-label="图片背景预览">
                <li v-for="(source, index) in backgroundSources" :key="index">
                  <label class="relative block" :class="{ 'cursor-pointer': !slideshow }">
                    <input v-if="!slideshow" v-model="selectedImage" type="radio" name="background-image" :value="index"
                      :aria-label="`选择图片 ${index + 1}`" class="absolute right-2 top-2 accent-white"
                      :disabled="backgroundBusy" />
                    <img :src="source" :alt="`背景图片 ${index + 1}`" loading="lazy" decoding="async"
                      class="block aspect-video w-full rounded-lg bg-black/30 object-contain"
                      :class="{ 'ring-2 ring-inset ring-white/65': !slideshow && selectedImage === index }" />
                  </label>
                </li>
              </ol>

            </div>
            <footer class="mt-2 flex shrink-0 justify-end border-t border-white/10 pt-2">
              <button type="button" class="theme-card !px-3 !py-1.5 text-xs disabled:opacity-50"
                :disabled="backgroundBusy || !canApplyBackground" @click="applyBackground">
                {{ viewingAppliedBackground ? '撤销' : '应用' }}
              </button>
            </footer>
          </section>
          <LyricGlowPalette v-else :key="lyricTheme" :color="glow.color" @change="setLyricGlow({ color: $event })" />
        </div>
      </Transition>
    </div>
  </SideDrawer>
</template>

<style scoped>
.theme-layout {
  display: grid;
  flex: 1;
  min-height: 0;
  grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr) minmax(0, 0fr);
  transition: grid-template-columns 220ms ease;
}

.theme-layout-with-side-panel {
  grid-template-columns: minmax(0, 1.2fr) minmax(0, 1fr) minmax(0, 1fr);
}

.theme-settings {
  margin-inline-start: 10px;
}

.palette-panel {
  display: grid;
  min-height: 0;
  min-width: 0;
  overflow: hidden;
}

.palette-panel>* {
  margin-inline-start: 10px;
}

.palette-enter-active,
.palette-leave-active {
  transition: opacity 220ms ease, transform 220ms ease;
}

.palette-enter-from,
.palette-leave-to {
  opacity: 0;
  transform: translateX(10px);
}

.theme-list {
  display: grid;
  min-height: 0;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  align-content: start;
  gap: 8px;
  overflow: auto;
  overscroll-behavior: contain;
}

.glow-control {
  display: flex;
  width: 100%;
  min-width: 0;
  min-height: 36px;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 5px 8px;
  color: inherit;
  font: inherit;
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}

.glow-control {
  border: 1px solid rgb(255 255 255 / 12%);
  border-radius: 9px;
  background: rgb(255 255 255 / 5%);
}

.glow-control:hover {
  background: rgb(255 255 255 / 12%);
}

.glow-control:focus-visible {
  outline: 2px solid #b9c7ff;
  outline-offset: 2px;
}

.switch-track {
  display: flex;
  align-items: center;
  flex: 0 0 29px;
  height: 17px;
  padding: 2px;
  box-sizing: border-box;
  border: 1px solid rgb(255 255 255 / 25%);
  border-radius: 999px;
  background: rgb(255 255 255 / 12%);
  transition: background .16s ease;
}

.switch-track>span {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  background: #f4f5fb;
  transition: transform .16s ease;
}

[aria-checked='true'] .switch-track {
  background: var(--accent, #929ee1);
}

[aria-checked='true'] .switch-track>span {
  transform: translateX(12px);
}

@media (max-width: 540px) {
  .theme-layout {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 7px;
    transition: none;
  }

  .theme-settings,
  .palette-panel>* {
    margin-inline-start: 0;
  }

  .theme-list {
    grid-template-columns: minmax(0, 1fr);
    gap: 5px;
  }

  .theme-list .theme-preview {
    height: 65px;
  }

  .theme-layout-with-side-panel,
  .theme-layout:has(.palette-leave-active) {
    grid-template-rows: auto minmax(0, 1fr);
  }

  :is(.theme-layout-with-side-panel, .theme-layout:has(.palette-leave-active)) .theme-list {
    grid-column: 1 / -1;
    grid-template-columns: none;
    grid-auto-flow: column;
    grid-auto-columns: 78px;
    overflow-x: auto;
    overflow-y: hidden;
  }

  :is(.theme-layout-with-side-panel, .theme-layout:has(.palette-leave-active)) .theme-list .theme-preview {
    height: 45px;
  }
}

@media (prefers-reduced-motion: reduce) {

  .switch-track,
  .switch-track>span,
  .theme-layout,
  .palette-enter-active,
  .palette-leave-active {
    transition: none;
  }

  .palette-enter-from,
  .palette-leave-to {
    transform: none;
  }
}

.theme-card {
  min-width: 0;
  padding: 5px;
  color: inherit;
  text-align: left;
  background: rgba(255, 255, 255, 0.025);
  border: 1px solid rgba(255, 255, 255, 0.1);
  border-radius: 14px;
  cursor: pointer;
  transition: background 180ms, border-color 180ms;
}

.theme-card:hover {
  background: rgba(255, 255, 255, 0.08);
}

.theme-card[aria-pressed="true"] {
  border-color: rgba(255, 255, 255, 0.5);
  background: rgba(255, 255, 255, 0.08);
}

.theme-card:focus-visible {
  outline: 2px solid #b9c7ff;
  outline-offset: 3px;
}

.theme-preview {
  display: block;
  width: 100%;
  height: 100px;
  border-radius: 9px;
  object-fit: cover;
}

.starfield-preview {
  background:
    radial-gradient(circle at 64% 18%, #f3e6ff 0 1px, transparent 3px),
    radial-gradient(circle at 34% 65%, #bcdfff 0 1px, transparent 2px),
    radial-gradient(circle at 80% 69%, #9bc6ff 0 1px, transparent 3px),
    radial-gradient(circle at 19% 29%, #9bc6ff 0 1px, transparent 2px),
    radial-gradient(circle at 69% 49%, #b9d2ff 0 1px, transparent 2px),
    radial-gradient(ellipse at 77% 31%, #33244f, transparent 55%),
    radial-gradient(ellipse at 16% 76%, #1c3855, #030306 70%);
}

.theme-caption {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 4px 4px;
  font-size: 11px;
  color: #ffffffb0;
}

.selected-mark {
  color: #fff;
  font-size: 11px;
}
</style>
