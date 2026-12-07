<script setup lang="ts">
import logoMark from '../assets/logo-mark.png';
import PlatformIcon from './PlatformIcon.vue';

const props = defineProps<{ platform: { id: string; name: string; mark: string }; topInset: number; phase?: 'loading' | 'error' }>();
const emit = defineEmits<{ login: []; retry: []; switch: [direction: 1 | -1] }>();

// Swiping the guest page changes platform: up goes forward, down goes back.
const SWIPE_MIN = 42;
let start: { x: number; y: number } | null = null;

function onTouchStart(event: TouchEvent): void {
  if (props.phase === 'loading') return;
  const point = event.touches[0];
  if (!point) return;
  start = { x: point.clientX, y: point.clientY };
}

function onTouchEnd(event: TouchEvent): void {
  const origin = start;
  start = null;
  if (!origin || props.phase === 'loading') return;
  const point = event.changedTouches[0];
  if (!point) return;
  const dx = point.clientX - origin.x;
  const dy = point.clientY - origin.y;
  if (Math.abs(dy) < SWIPE_MIN || Math.abs(dy) < Math.abs(dx) * 1.15) return;
  emit('switch', dy < 0 ? 1 : -1);
}

// Desktop uses the wheel for the same gesture: one notch scrolls one platform.
const WHEEL_STEP = 40;
const WHEEL_COOLDOWN = 260;
let wheelTravel = 0;
let wheelLockedUntil = 0;

function onWheel(event: WheelEvent): void {
  const node = event.currentTarget as HTMLElement | null;
  if (!node || props.phase === 'loading') return;
  const now = performance.now();
  if (now < wheelLockedUntil) {
    event.preventDefault();
    return;
  }
  // Let the page scroll normally while it still has content to reveal.
  if (node.scrollHeight > node.clientHeight + 2) {
    const atTop = node.scrollTop <= 0;
    const atBottom = node.scrollTop + node.clientHeight >= node.scrollHeight - 2;
    if ((event.deltaY < 0 && !atTop) || (event.deltaY > 0 && !atBottom)) return;
  }
  event.preventDefault();
  const delta = event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY;
  wheelTravel += delta;
  if (Math.abs(wheelTravel) < WHEEL_STEP) return;
  const direction: 1 | -1 = wheelTravel > 0 ? 1 : -1;
  wheelTravel = 0;
  wheelLockedUntil = now + WHEEL_COOLDOWN;
  emit('switch', direction);
}
</script>

<template>
  <section class="guest-home absolute inset-0 z-0 flex touch-pan-y overflow-auto px-[clamp(24px,8vw,112px)]
    py-[max(20px,var(--guest-top-inset))] max-[720px]:px-[26px]" :data-platform="platform.id" :data-phase="phase"
    :style="{ '--guest-top-inset': topInset + 'px' }"
    aria-labelledby="guest-heading" @touchstart.passive="onTouchStart" @touchend.passive="onTouchEnd" @wheel="onWheel">
    <div class="m-auto grid w-full max-w-[1030px] grid-cols-[minmax(250px,.95fr)_minmax(0,1.05fr)]
      items-center gap-[clamp(30px,6vw,88px)] max-[720px]:max-w-[420px] max-[720px]:grid-cols-1
      max-[720px]:gap-[18px] max-[720px]:text-center">
      <div class="relative z-1 min-w-0">
        <div aria-live="polite" aria-atomic="true">
          <h1 id="guest-heading" class="guest-heading m-0 whitespace-nowrap text-[clamp(28px,5.3vw,70px)]
            font-[650] leading-tight max-[720px]:text-[clamp(26px,8vw,52px)]">
            <template v-if="phase === 'loading'">正在同步<span>歌单</span></template>
            <template v-else-if="phase === 'error'">同步<span>暂未完成</span></template>
            <template v-else>连接你的<span>音乐</span></template>
          </h1>
          <p class="mb-[30px] mt-[18px] text-[clamp(13px,1.55vw,16px)] leading-relaxed text-[#d2cddc]
            max-[720px]:mb-[22px] max-[720px]:mt-3">
            {{ phase === 'loading' ? `正在从${platform.name}载入你的音乐。` : phase === 'error' ? '请重试同步你的歌单与收藏。' : '登录音乐平台，同步你的歌单与收藏。' }}
          </p>
        </div>
        <div v-if="phase === 'loading'" class="guest-sync-track" aria-hidden="true"><span></span></div>
        <button v-else type="button" class="guest-login" @click="phase === 'error' ? emit('retry') : emit('login')">
          <PlatformIcon :platform="platform.id" :mark="platform.mark" class="guest-platform-icon" />
          <span>{{ phase === 'error' ? '重试同步' : `登录${platform.name}` }}</span>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12h14m-6-6 6 6-6 6" /></svg>
        </button>
      </div>

      <div class="guest-art relative isolate grid aspect-square w-[min(100%,490px,69vh)] place-items-center
        justify-self-center max-[720px]:row-start-1 max-[720px]:w-[min(62vw,34vh,240px)]" aria-hidden="true">
        <div class="guest-record">
          <div class="guest-record-label">
            <img :src="logoMark" alt="" draggable="false" />
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.guest-home {
  --guest-brand-color: #a27ac4;
  --guest-accent: #e1cbf1;
  --guest-shadow: color-mix(in srgb, var(--guest-brand-color) 21%, #09090e);
  --guest-record-dark: color-mix(in srgb, var(--guest-brand-color) 19%, #0b090e);
  --guest-record-light: color-mix(in srgb, var(--guest-brand-color) 62%, #120f18);
  --guest-login-color: color-mix(in srgb, var(--guest-accent) 53%, #fff);
  --guest-wash: color-mix(in srgb, var(--guest-shadow) 82%, transparent);
  --guest-halo: color-mix(in srgb, var(--guest-brand-color) 37%, transparent);
  background: linear-gradient(90deg, var(--guest-wash), transparent 90%);
}
.guest-home[data-platform="netease"] { --guest-brand-color: #ef334a; --guest-accent: #ffb7bf; }
.guest-home[data-platform="qq"] { --guest-brand-color: #ecbe43; --guest-accent: #ffe39a; }
.guest-home[data-platform="kugou"] { --guest-brand-color: #279eea; --guest-accent: #b6e1ff; }
.guest-home[data-platform="qishui"] { --guest-brand-color: #49d698; --guest-accent: #b4f2d4; }
.guest-heading {
  color: #f7f5fc;
  font-family: 'PingFang SC', 'Microsoft YaHei', system-ui, sans-serif;
  letter-spacing: -.04em;
}
.guest-heading span { color: var(--guest-accent); }
.guest-login {
  display: inline-flex;
  min-height: 48px;
  max-width: 100%;
  align-items: center;
  gap: 10px;
  border: 1px solid #fff7;
  border-radius: 999px;
  padding: 9px 13px;
  background: var(--guest-login-color);
  color: var(--guest-shadow);
  font: inherit;
  font-size: 13px;
  font-weight: 650;
  cursor: pointer;
  transition: background-color 150ms ease, transform 150ms ease;
}
.guest-login:hover { transform: translateY(-1px); background: #fff; }
.guest-login:active { transform: translateY(0); }
.guest-login:focus-visible { outline: 2px solid var(--guest-accent); outline-offset: 4px; }
.guest-platform-icon { width: 21px; height: 21px; border-radius: 50%; }
.guest-login svg {
  width: 15px;
  height: 15px;
  margin-left: 4px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.6;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.guest-sync-track {
  display: inline-block;
  width: min(158px, 100%);
  height: 3px;
  overflow: hidden;
  border-radius: 999px;
  background: rgb(255 255 255 / 16%);
}
.guest-sync-track span {
  display: block;
  width: 42%;
  height: 100%;
  border-radius: inherit;
  background: var(--guest-accent);
  animation: sync-sweep 1.55s ease-in-out infinite;
}
@keyframes sync-sweep {
  from { transform: translateX(-100%); }
  to { transform: translateX(240%); }
}
.guest-art::before {
  position: absolute;
  z-index: -1;
  inset: -13%;
  background: radial-gradient(ellipse at 52% 52%, var(--guest-halo), transparent 68%);
  content: '';
}
.guest-record {
  display: grid;
  width: 90%;
  aspect-ratio: 1;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--guest-accent) 32%, transparent);
  border-radius: 50%;
  transform: rotate(-14deg) scaleY(.89);
  background:
    repeating-radial-gradient(circle, transparent 0 3px,
      color-mix(in srgb, var(--guest-accent) 9%, transparent) 3.5px 4.2px, #05020b55 4.4px 5px),
    conic-gradient(from -12deg, var(--guest-record-dark) 0deg, var(--guest-record-light) 42deg,
      var(--guest-record-dark) 82deg 154deg, var(--guest-record-light) 221deg, var(--guest-record-dark) 254deg 360deg);
  box-shadow: 0 22px 42px #06030d88, 0 3px 0 #110c1b, inset 0 0 15px #080612a6;
}
.guest-record-label {
  display: grid;
  width: 34%;
  aspect-ratio: 1;
  place-items: center;
  border: 1px solid color-mix(in srgb, var(--guest-accent) 44%, transparent);
  border-radius: 50%;
  background: radial-gradient(circle at 36% 22%, var(--guest-record-light), var(--guest-record-dark) 79%);
  box-shadow: 0 0 0 4px var(--guest-record-dark), 0 0 0 5px color-mix(in srgb, var(--guest-accent) 29%, transparent);
}
.guest-record-label img { width: 38%; height: auto; transform: rotate(14deg); opacity: .9; }
.guest-home[data-phase="loading"] .guest-record-label img { animation: sync-spin 7s linear infinite; }
@keyframes sync-spin { to { transform: rotate(374deg); } }
@media (max-width: 720px) {
  .guest-home { background: linear-gradient(0deg, var(--guest-wash), transparent 86%); }
}
@media (prefers-reduced-motion: reduce) {
  .guest-login { transition: none; }
  .guest-login:hover { transform: none; }
  .guest-sync-track span, .guest-home[data-phase="loading"] .guest-record-label img { animation: none; }
}
</style>
