<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from './lib/liquidGlassSurface';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { useRoute, useRouter } from 'vue-router';
import FpsDebug from './components/FpsDebug.vue';
import { fpsDebugEnabled } from './lib/fpsDebug';
import HelloWriting from './components/HelloWriting.vue';
import TitleBar from './components/TitleBar.vue';
import { t } from './lib/i18n';
import WindowResize from './components/WindowResize.vue';
import SettingsView from './views/SettingsView.vue';
import PlatformView from './views/PlatformView.vue';
import { isMobile } from './lib/platform';
import { isWindowFullscreen, isWindowMaximized, onWindowResized, toggleFullscreenWindow } from './lib/window';

const HELLO_GRADIENT = ['#ff6b6b', '#ffb86b', '#ffe066', '#7bd88f', '#5aa9e6', '#b388eb'];

const route = useRoute();
const router = useRouter();

const phase = ref<'hello' | 'ready'>('hello');
const maximized = ref(false);
const fullscreen = ref(false);
const titleVisible = ref(false);
let titleTimer: number | undefined;
let sessionRenewalTimer: number | undefined;
const desktop = computed(() => !isMobile);
// Fullscreen covers the screen edge to edge, so the window rounding has to go too:
// otherwise the desktop shows through the corners.
const squareCorners = computed(() => isMobile || maximized.value || fullscreen.value);
watch(squareCorners, (square) => {
  document.documentElement.style.setProperty('--window-radius', square ? '0px' : '30px');
}, { immediate: true });
const bare = computed(() => Boolean(route.meta.bare));
const settingsPage = computed(() => route.path === '/' && route.query.panel === 'settings');
const platformPage = computed(() => route.path === '/' && route.query.panel === 'platform');
const platformClosing = ref(false);
let platformCloseTimer: number | undefined;

function closePlatform(): void {
  if (platformClosing.value || !platformPage.value) return;
  platformClosing.value = true;
  platformCloseTimer = window.setTimeout(() => {
    platformCloseTimer = undefined;
    if (!platformPage.value) return;
    const query = { ...route.query };
    delete query.panel;
    delete query.platform;
    delete query.from;
    void router.replace({ path: route.path, query });
  }, reducedMotion() ? 0 : 180);
}

watch(platformPage, () => {
  window.clearTimeout(platformCloseTimer);
  platformCloseTimer = undefined;
  platformClosing.value = false;
});


const settingsClosing = ref(false);

function closeSettings(): void {
  if (settingsClosing.value) return;
  settingsClosing.value = true;
  window.setTimeout(() => {
    settingsClosing.value = false;
    const query = { ...route.query };
    delete query.panel;
    void router.replace({ path: route.path, query });
  }, 180);
}


const hidePlayer = computed(() => route.meta.hidePlayer || route.path === '/platform');

function onTitleMove(event: MouseEvent): void {
  if (!desktop.value) return;
  if (event.clientY <= 72) {
    window.clearTimeout(titleTimer);
    titleTimer = undefined;
    if (event.clientY <= 32) titleVisible.value = true;
    return;
  }
  if (titleVisible.value && titleTimer === undefined) {
    titleTimer = window.setTimeout(() => {
      titleVisible.value = false;
      titleTimer = undefined;
    }, 300);
  }
}

function onTitleLeave(): void {
  window.clearTimeout(titleTimer);
  titleTimer = undefined;
  titleVisible.value = false;
}

const navItems = [
  { labelKey: 'nav.library', to: '/' },
  { labelKey: 'nav.recent', to: '/recent' },
  { labelKey: 'nav.liked', to: '/liked' },
  { labelKey: 'nav.settings', to: '/settings' },
];

let unlistenResize: (() => void) | null = null;
let enterTimer: number | undefined;

function enterApp(): void {
  if (phase.value === 'ready') return;
  window.clearTimeout(enterTimer);
  enterTimer = window.setTimeout(() => {
    phase.value = 'ready';
  }, 140);
}

function reducedMotion(): boolean {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
}

function animate(el: Element, frames: Keyframe[], options: KeyframeAnimationOptions, done: () => void): void {
  const animation = el.animate(frames, { ...options, duration: reducedMotion() ? 1 : options.duration });
  animation.onfinish = () => done();
}

const enterHello = (el: Element, done: () => void) =>
  animate(
    el,
    [
      { opacity: 0, transform: 'scale(1.04)' },
      { opacity: 1, transform: 'scale(1)' },
    ],
    { duration: 520, easing: 'ease' },
    done,
  );

const leaveHello = (el: Element, done: () => void) =>
  animate(
    el,
    [
      { opacity: 1, transform: 'scale(1)' },
      { opacity: 0, transform: 'scale(1.04)' },
    ],
    { duration: 230, easing: 'ease' },
    done,
  );

const slideEnter = (el: Element, done: () => void) =>
  animate(
    el,
    [
      { opacity: 0, transform: 'translateX(28px)' },
      { opacity: 1, transform: 'translateX(0)' },
    ],
    { duration: 260, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
    done,
  );

const slideLeave = (el: Element, done: () => void) =>
  animate(
    el,
    [
      { opacity: 1, transform: 'translateX(0)' },
      { opacity: 0, transform: 'translateX(-28px)' },
    ],
    { duration: 200, easing: 'ease' },
    done,
  );

const enterShell = (el: Element, done: () => void) =>
  animate(
    el,
    [
      { opacity: 0, transform: 'scale(0.99)' },
      { opacity: 1, transform: 'scale(1)' },
    ],
    { duration: 480, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
    done,
  );

/** F11 mirrors the title-bar button: native fullscreen, which also covers the taskbar. */
async function onFullscreenKey(event: KeyboardEvent): Promise<void> {
  if (event.key !== 'F11') return;
  event.preventDefault();
  // Holding F11 auto-repeats; ignore repeats so the state does not flip repeatedly.
  if (event.repeat) return;
  await toggleAppFullscreen();
}

async function toggleAppFullscreen(): Promise<void> {
  fullscreen.value = await toggleFullscreenWindow();
  // Re-read both flags: the OS settles asynchronously, and a stale `maximized`
  // would keep the window radius at 0 (square corners) and freeze the buttons.
  const sync = async () => {
    fullscreen.value = await isWindowFullscreen();
    maximized.value = await isWindowMaximized();
  };
  await sync();
  window.setTimeout(() => { void sync(); }, 140);
}

onMounted(async () => {
  const renewSessions = () => { void invoke('renew_music_sessions').catch(() => { }); };
  renewSessions();
  sessionRenewalTimer = window.setInterval(renewSessions, 2 * 60 * 60 * 1000);
  window.addEventListener('mousemove', onTitleMove);
  document.addEventListener('mouseleave', onTitleLeave);
  window.addEventListener('keydown', onFullscreenKey);
  if (!desktop.value) return;
  maximized.value = await isWindowMaximized();
  fullscreen.value = await isWindowFullscreen();
  unlistenResize = await onWindowResized(async () => {
    maximized.value = await isWindowMaximized();
    fullscreen.value = await isWindowFullscreen();
  });
});

onBeforeUnmount(() => {
  window.clearInterval(sessionRenewalTimer);
  window.clearTimeout(platformCloseTimer);
  window.clearTimeout(enterTimer);
  window.clearTimeout(titleTimer);
  window.removeEventListener('mousemove', onTitleMove);
  document.removeEventListener('mouseleave', onTitleLeave);
  window.removeEventListener('keydown', onFullscreenKey);
  unlistenResize?.();
});
</script>

<template>
  <div class="relative h-full w-full overflow-hidden bg-transparent">
    <Transition :css="false" @enter="enterHello" @leave="leaveHello">
      <div v-if="phase === 'hello'"
        class="absolute inset-0 flex cursor-pointer flex-col items-center justify-center gap-[22px]" @click="enterApp">
        <div
          class="pointer-events-none absolute aspect-square w-[min(72vw,680px)] rounded-full bg-[radial-gradient(circle,rgba(179,136,235,0.16),transparent_62%)] blur-[10px]"
          aria-hidden="true"></div>
        <HelloWriting text="MODO" :height="isMobile ? 108 : 136" :stroke-width="1.9" :gradient="HELLO_GRADIENT"
          :duration="1250" :delay="90" :start-on-visible="false" aria-label="MODO" @done="enterApp" />
        <span v-if="desktop"
          class="animate-[hint-in_280ms_ease_350ms_forwards] text-xs tracking-[0.16em] text-white/30 opacity-0 motion-reduce:animate-none motion-reduce:opacity-100">
          点击任意处跳过
        </span>
      </div>
    </Transition>

    <Transition :css="false" @enter="enterShell">
      <div v-if="phase === 'ready'"
        class="app-shell absolute inset-0 flex flex-col overflow-hidden shadow-[inset_0_0_0_1px_rgba(255,255,255,0.08)]">
        <div class="pointer-events-none absolute inset-0 z-0" aria-hidden="true">
          <div class="absolute -left-24 top-[-12%] h-[420px] w-[420px] rounded-full bg-[#b388eb]/12 blur-[110px]"></div>
          <div
            class="absolute bottom-[-18%] right-[-10%] h-[480px] w-[480px] rounded-full bg-[#5aa9e6]/10 blur-[120px]">
          </div>
        </div>
        <div v-if="desktop" class="pointer-events-none absolute inset-x-0 top-0 z-40" :class="[
          settingsPage ? 'shadow-[inset_0_-1px_rgba(255,255,255,0.08)]' : 'transition-[transform,opacity] duration-300 ease-out',
          settingsPage || titleVisible ? 'translate-y-0 opacity-100' : '-translate-y-full opacity-0',
        ]">
          <TitleBar class="pointer-events-auto bg-transparent" :maximized="maximized" :fullscreen="fullscreen"
            title="MODO" @toggle-fullscreen="toggleAppFullscreen" />
        </div>

        <div class="relative flex min-h-0 flex-1 overflow-hidden"
          :class="desktop && route.path !== '/' ? 'pt-[50px]' : ''"
          :style="{ '--home-titlebar-space': desktop ? '50px' : '0px' }">
          <aside v-if="!bare && desktop"
            class="flex w-[208px] shrink-0 flex-col justify-between border-r border-line bg-surface px-3 pb-[14px] pt-[18px]">
            <nav class="flex flex-col gap-[2px]">
              <RouterLink v-for="item in navItems" :key="item.to" :to="item.to" class="nav-item"
                exact-active-class="bg-surface-raised text-ink">
                {{ t(item.labelKey) }}
              </RouterLink>
            </nav>
            <p class="text-caption px-3">{{ t('nav.localMusic') }}</p>
          </aside>
          <main class="relative flex min-w-0 flex-1 flex-col overflow-hidden">
            <RouterView v-slot="{ Component, route: current }">
              <Transition :css="false" mode="out-in" @enter="slideEnter" @leave="slideLeave">
                <KeepAlive :include="['HomeView']">
                  <component :is="Component" :key="current.path" />
                </KeepAlive>
              </Transition>
            </RouterView>
          </main>
        </div>
        <div v-show="!hidePlayer" id="global-player" class="pointer-events-none absolute inset-0 z-30"></div>
        <div v-if="settingsPage" class="settings-layer fixed inset-0 z-60 flex items-center justify-center"
          :class="{ 'is-closing': settingsClosing }">
          <div class="settings-scrim absolute inset-0 rounded-[var(--window-radius,30px)] bg-black/[0.12]"
            aria-hidden="true" @click="closeSettings"></div>
          <div v-liquid-glass data-glass-zoom
            class="settings-panel relative box-border flex overflow-hidden rounded-[40px] text-ink
              w-[min(920px,calc(100vw_-_24px))] h-[min(700px,calc(100dvh_-_32px))]"
            role="dialog" aria-modal="true" :aria-label="t('nav.settings')">
            <SettingsView @close="closeSettings" />
          </div>
        </div>
        <div v-if="platformPage" class="settings-layer fixed inset-0 z-60 flex items-center justify-center"
          :class="{ 'is-closing': platformClosing }">
          <div class="settings-scrim absolute inset-0 rounded-[var(--window-radius,30px)] bg-black/[0.12]"
            aria-hidden="true" @click="closePlatform"></div>
          <div v-liquid-glass data-glass-zoom
            class="settings-panel relative box-border flex overflow-hidden rounded-[40px] text-ink
              w-[min(920px,calc(100vw_-_24px))] h-[min(700px,calc(100dvh_-_32px))]"
            role="dialog" aria-modal="true" :aria-label="t('settings.section.platform')">
            <PlatformView embedded
              :platform="typeof route.query.platform === 'string' ? route.query.platform : undefined"
              :return-after-connect="route.query.from === 'home'" @close="closePlatform" />
          </div>
        </div>
      </div>
    </Transition>

    <FpsDebug v-if="fpsDebugEnabled" />
    <WindowResize v-if="desktop" />
  </div>
</template>

<style scoped>
.app-shell {
  border-radius: var(--window-radius, 30px);
  /* Clip viewport-fixed scene layers even when the player controls are hidden. */
  clip-path: inset(0 round var(--window-radius, 30px));
}

.settings-dialog {
  box-sizing: border-box;
  width: min(920px, calc(100vw - 24px));
  height: min(700px, calc(100dvh - 32px));
  max-width: none;
  max-height: none;
  padding: 0;
  overflow: hidden;
  border-radius: 20px;
  color: var(--color-ink, #f6f6f7);
}

/* Settings is a plain element stack, not <dialog>: the UA dialog theme kept
   overriding the panel's own background/backdrop, so the panel owns everything.
   Layout/外观 now lives in UnoCSS utilities on the element; only what utilities
   cannot express stays here: keyframe animations, the state-driven `is-closing`
   hooks, `:deep()` into SettingsView, and the backdrop-filter fallbacks. */
.settings-scrim {
  animation: settings-backdrop-in 260ms ease-out;
}

.settings-layer.is-closing .settings-scrim {
  animation: settings-backdrop-out 180ms ease-in forwards;
}

/* The console is small so its glass needs no blur; the settings panel is large and
   its content would sit on top of the page text behind it, so a light blur keeps it
   readable while the border/shadow/optics stay identical to the player console. */
.settings-panel.has-optics {
  backdrop-filter: blur(6px) saturate(1.4) var(--glass-filter);
}

/* On phones the panel is nearly full-screen over the cover wall, so the frosted
   layer needs to be deeper for the list to stay readable. */
@media (max-width: 640px) {
  .settings-panel.has-optics {
    backdrop-filter: blur(20px) saturate(1.4) var(--glass-filter);
  }
  /* Android WebView has no SVG backdrop filter, so the panel is a flat surface
     there; give it a deeper blur so the list stays readable. */
  .settings-panel.liquid-glass-flat {
    backdrop-filter: blur(24px) saturate(1.2);
    -webkit-backdrop-filter: blur(24px) saturate(1.2);
  }
}

.settings-panel {
  /* Box model comes from utilities; the 1px bright edge and the deep shadow stay
     here because arbitrary-value shadows with commas need more escaping than they
     are worth in a class list. */
  border: 1px solid rgb(255 255 255 / 15%);
  box-shadow: inset 0 1px 0 rgb(255 255 255 / 30%), 0 30px 80px rgb(0 0 0 / 55%);
  animation: settings-in 260ms cubic-bezier(0.22, 1, 0.36, 1);
}

.settings-layer.is-closing .settings-panel {
  animation: settings-out 180ms cubic-bezier(0.4, 0, 1, 1) forwards;
}

/* The glass surfaces colour every focus ring blue (#a9d5ff); the settings search
   field does not need one. `:deep` is required because the input lives in the
   child SettingsView, and !important beats the glass focus-visible rule. */
.settings-panel :deep(input[type='search']:focus),
.settings-panel :deep(input[type='search']:focus-visible) {
  outline: none !important;
}

.settings-dialog[open] {
  display: flex;
  animation: settings-in 260ms cubic-bezier(0.22, 1, 0.36, 1);
}

.settings-dialog.is-closing {
  animation: settings-out 180ms cubic-bezier(0.4, 0, 1, 1) forwards;
}

.settings-dialog::backdrop {
  background: rgb(0 0 0 / 12%);
  border-radius: var(--window-radius, 30px);
  animation: settings-backdrop-in 260ms ease-out;
}

.settings-dialog.is-closing::backdrop {
  animation: settings-backdrop-out 180ms ease-in forwards;
}

@keyframes settings-in {
  from {
    opacity: 0;
    transform: translateY(16px) scale(0.965);
  }

  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

@keyframes settings-out {
  from {
    opacity: 1;
    transform: translateY(0) scale(1);
  }

  to {
    opacity: 0;
    transform: translateY(10px) scale(0.97);
  }
}

@keyframes settings-backdrop-in {
  from {
    opacity: 0;
  }

  to {
    opacity: 1;
  }
}

@keyframes settings-backdrop-out {
  from {
    opacity: 1;
  }

  to {
    opacity: 0;
  }
}
</style>

<style>
html,
body {
  touch-action: pan-x pan-y;
  overscroll-behavior: none;
  -webkit-text-size-adjust: 100%;
  text-size-adjust: 100%;
}
</style>


<style>
* {
  scrollbar-width: none;
  -ms-overflow-style: none;
}

*::-webkit-scrollbar {
  width: 0;
  height: 0;
  display: none;
}

[data-lyric-glow] {
  --lyric-glow-shadow: 0 0 .13em var(--lyric-glow-color),
    0 0 .38em var(--lyric-glow-color), 0 0 .7em color-mix(in srgb, var(--lyric-glow-color) 60%, transparent);
}

[data-custom-lyric-background] .theme-background-surface {
  background: transparent !important;
}

[data-custom-lyric-background] .theme-native-background {
  visibility: hidden;
}

[data-lyric-glow='line'] .lyric-glow-line,
[data-lyric-glow='characters'] .lyric-glow-glyph {
  text-shadow: var(--lyric-glow-shadow);
}

@media (prefers-reduced-motion: no-preference) {
  [data-lyric-glow='characters'] .lyric-glow-glyph {
    animation: lyric-glyph-light .25s ease var(--lyric-glow-delay, 0ms) both;
  }
}

@keyframes lyric-glyph-light {
  from {
    text-shadow: 0 0 0 transparent;
  }

  to {
    text-shadow: var(--lyric-glow-shadow);
  }
}
</style>
