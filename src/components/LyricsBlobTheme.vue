<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watchPostEffect } from 'vue';
import GlowLyricText from './GlowLyricText.vue';
import { isMobile } from '../lib/platform';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  time?: number;
  trackDuration?: number;
  cover?: string;

}>();

const stage = ref<HTMLElement>();
const lyricsPanel = ref<HTMLElement>();
let reshapeTimer: number | undefined;
let shapeIndex = 0;
const shapeSelectors = ['.blob-tl', '.blob-tr', '.blob-bl', '.blob-br', '.lyric-shape', '.cover-art'];
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');
const rows = computed(() => [-1, 0, 1].flatMap(offset => {
  const index = props.active + offset;
  const line = props.lines[index];
  return line?.text.trim() ? [{ line, index, offset }] : [];
}));
const glyphs = computed(() => Array.from(props.lines[props.active]?.text ?? ''));
const litCount = computed(() => {
  const line = props.lines[props.active];
  if (!line) return 0;
  const end = props.lines[props.active + 1]?.time ?? (props.trackDuration || line.time + 4);
  const ratio = ((props.time ?? line.time) - line.time) / Math.max(.1, end - line.time);
  return Math.floor(Math.min(1, Math.max(0, ratio)) * glyphs.value.length);
});

function reshape(): void {
  if (document.hidden || reduceMotion.matches) return;
  // Give each shape its own phase in the original 2.1 s morph cycle.
  const selector = shapeSelectors[shapeIndex++ % shapeSelectors.length];
  if (props.backgroundOnly && !selector.startsWith('.blob')) return;
  const shape = stage.value?.querySelector<HTMLElement>(selector);
  if (!shape || shape.closest('[data-custom-lyric-background] .theme-native-background')) return;
  const radius = () => Math.floor(42 + Math.random() * 34) + '%';
  const corners = () => Array.from({ length: 4 }, radius).join(' ');
  shape.style.borderRadius = corners() + ' / ' + corners();
}

onMounted(() => {
  if (isMobile) return;
  reshape();
  reshapeTimer = window.setInterval(reshape, 2100 / shapeSelectors.length);
});
onBeforeUnmount(() => window.clearInterval(reshapeTimer));
watchPostEffect(onCleanup => {
  const panel = lyricsPanel.value;
  const current = panel?.querySelector<HTMLElement>('.line.current');
  if (!panel || !current || props.backgroundOnly || !rows.value.length) return;
  const observer = new ResizeObserver(([entry]) => {
    const height = entry.borderBoxSize?.[0]?.blockSize ?? entry.contentRect.height;
    panel.style.setProperty('--line-height', `${height}px`);
  });
  observer.observe(current);
  onCleanup(() => observer.disconnect());
});
</script>

<template>
  <div ref="stage" class="stage theme-background-surface absolute inset-0 overflow-hidden" :class="{ 'mobile-render': isMobile }">
    <div class="scenery theme-native-background absolute inset-0 pointer-events-none" aria-hidden="true">
      <div class="blob blob-tl"></div>
      <div class="blob blob-tr"></div>
      <div class="blob blob-bl"></div>
      <div class="blob blob-br"></div>
    </div>

    <div v-show="!backgroundOnly" class="composition absolute inset-0 grid items-center">
      <div ref="lyricsPanel" class="lyrics relative text-center">
        <div class="lyric-shape absolute inset-0" aria-hidden="true"></div>
      <TransitionGroup name="phrase">
        <p v-for="row in rows" :key="row.index + ':' + row.line.time + ':' + row.line.text"
          class="line absolute m-0" role="button" tabindex="0" :data-lyric-seek="row.line.time"
          :class="{ current: row.offset === 0 }" :style="{ '--slot': row.offset }">
          <template v-if="row.offset === 0">
            <span class="sr-only">{{ row.line.text }}</span>
            <span class="phrase-depth relative block" aria-hidden="true">
              <span class="phrase-echo echo-amber absolute inset-0">{{ row.line.text }}</span>
              <span class="phrase-echo echo-green absolute inset-0">{{ row.line.text }}</span>
              <span class="lyric-glow-line relative"><span v-for="(glyph, index) in glyphs" :key="index"
                v-memo="[row.index, row.line.time, row.line.text, glyph, index < litCount]"
                class="lyric-glow-glyph" :class="{ lit: index < litCount }">{{ glyph }}</span></span>
            </span>
          </template>
          <GlowLyricText v-else :text="row.line.text" />
        </p>
      </TransitionGroup>
      </div>
      <div v-if="cover" class="cover-position relative aspect-square w-full">
        <div class="cover-art absolute inset-0 overflow-hidden">
          <img :src="cover" alt="专辑封面" class="cover-image absolute object-cover" />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.stage {
  --size: clamp(175px, 33vw, 365px);
  --out: calc(var(--size) * -.32);
  background: radial-gradient(ellipse at 19% 15%, #574020 0, transparent 44%),
    radial-gradient(ellipse at 85% 79%, #213e34, transparent 48%), #111a15;
}

.scenery { animation: scenery-camera 13s ease-in-out infinite alternate; }
@keyframes scenery-camera {
  from { transform: perspective(1100px) rotateY(-7deg) scale(1.15); }
  to { transform: perspective(1100px) rotateY(7deg) scale(1.23); }
}
.composition {
  grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
  gap: clamp(12px, 4vw, 85px);
  padding-inline: clamp(18px, 13vw, 245px);
}
.lyric-shape {
  inset: -3% -5%;
  border-radius: 55% 62% 47% 60% / 60% 48% 64% 52%;
  background: radial-gradient(ellipse at 30% 15%, #86603650, transparent 72%), #162820e8;
  box-shadow: inset 0 0 0 1px #e7c99a35, 0 16px 48px #080d09aa;
  transition: border-radius 1.35s ease;
  animation: lyric-shape-turn 14s ease-in-out infinite alternate;
  will-change: transform;
}
@keyframes lyric-shape-turn {
  from { transform: perspective(1200px) rotateY(-11deg) rotateZ(-2deg); }
  to { transform: perspective(1200px) rotateY(11deg) rotateZ(2deg); }
}
.cover-position { transform: translateY(clamp(16px, 5vh, 48px)); }
.cover-art {
  border-radius: 48% 58% 45% 57% / 52% 52% 46% 60%;
  box-shadow: 0 20px 54px #080d09c0, 0 0 0 1px #e7c99a52;
  transition: border-radius 1.35s ease;
  animation: blob-turn 19s linear infinite;
  will-change: transform;
}
.cover-image {
  width: 145%;
  height: 145%;
  max-width: none;
  inset: -22.5%;
  animation: blob-turn 19s linear infinite reverse;
}
@keyframes blob-turn { from { transform: rotate(0); } to { transform: rotate(1turn); } }

.blob {
  position: absolute;
  width: var(--size);
  height: var(--size);
  border-radius: 55% 62% 47% 60% / 60% 48% 64% 52%;
  transition: border-radius 1.5s ease-in-out;
  animation: drift 16s ease-in-out infinite alternate;
  will-change: transform;
  box-shadow: inset 0 0 0 1px #f9d9a43a, inset 14px 16px 65px #fff3cc25, inset -10px -22px 75px #100e12a8;
}

.blob-tl { top: var(--out); left: var(--out); background: linear-gradient(145deg, #d1924e, #5d3c2f 75%); }
.blob-tr { top: var(--out); right: var(--out); background: linear-gradient(35deg, #554947, #a38867); animation-direction: alternate-reverse; }
.blob-bl { bottom: var(--out); left: var(--out); background: linear-gradient(165deg, #83824d, #323d30); animation-duration: 19s; }
.blob-br { bottom: var(--out); right: var(--out); background: linear-gradient(145deg, #669682, #254238 70%); animation-duration: 21s; animation-direction: alternate-reverse; }

@keyframes drift {
  from { transform: translate(-4%, 2%) rotate(-8deg); }
  to { transform: translate(4%, -3%) rotate(10deg); }
}

.lyrics {
  min-height: max(clamp(190px, 36vh, 360px), calc(var(--row-gap) * 2 + 72px));
  transform: translateY(calc(-1 * clamp(16px, 5vh, 48px)));
  --row-gap: max(clamp(43px, 9vh, 86px), calc(var(--line-height, 0px) / 2 + 29px));
}
.line {
  left: 8%;
  right: 8%;
  top: 50%;
  color: #b4aa98;
  font-size: clamp(11px, 1.7vw, 24px);
  line-height: 1.22;
  text-wrap: balance;
  overflow-wrap: anywhere;
  transform: translateY(calc(-50% + var(--slot) * var(--row-gap) + var(--enter-shift, 0px)));
  transition: transform 420ms cubic-bezier(.22,.8,.3,1), opacity 260ms ease, color 260ms ease, font-size 420ms ease;
}

.line.current {
  color: #fff4df;
  font-size: clamp(19px, 3.3vw, 49px);
  font-weight: 720;
}
.lit { color: #ffc479; }
.phrase-depth {
  animation: lyric-focus 720ms cubic-bezier(.18, .72, .22, 1) both;
  transform-style: preserve-3d;
}
.phrase-echo { opacity: 0; pointer-events: none; animation: lyric-echo 720ms ease-out both; }
.echo-amber { --echo-x: -.16em; --echo-y: -.10em; color: #ffc479; }
.echo-green { --echo-x: .19em; --echo-y: .12em; color: #85c7af; }
@keyframes lyric-focus {
  from { transform: perspective(900px) translateZ(-210px) rotateX(-22deg); filter: blur(3px); opacity: .32; }
  68% { filter: blur(0); opacity: 1; }
  to { transform: perspective(900px) translateZ(0) rotateX(0); filter: blur(0); opacity: 1; }
}
@keyframes lyric-echo {
  from { opacity: .64; transform: translate3d(var(--echo-x), var(--echo-y), -45px); }
  to { opacity: 0; transform: translate3d(0, 0, 0); }
}
.phrase-enter-from { --enter-shift: 18px; opacity: 0; }
.phrase-leave-to { --enter-shift: -18px; opacity: 0; }
/* Slot transforms provide the movement without Vue's layout compensation. */
.phrase-move { transition: none !important; }

.mobile-render .scenery { animation: none; }
.mobile-render .blob {
  will-change: auto;
  box-shadow: inset 0 0 0 1px #f9d9a43a, inset -7px -12px 28px #100e1280;
}
.mobile-render .lyric-shape { box-shadow: inset 0 0 0 1px #e7c99a35, 0 10px 20px #080d0988; }
.mobile-render .cover-art { box-shadow: 0 10px 22px #080d0999, 0 0 0 1px #e7c99a52; }
.mobile-render .line { transition-property: transform, opacity; }
.mobile-render .phrase-depth { animation-name: lyric-focus-mobile; }
@keyframes lyric-focus-mobile {
  from { transform: perspective(900px) translateZ(-210px) rotateX(-22deg); opacity: .32; }
  to { transform: perspective(900px) translateZ(0) rotateX(0); opacity: 1; }
}

@media (prefers-reduced-motion: reduce) {
  .scenery, .lyric-shape { animation: none; transition: none; transform: none; }
  .cover-art, .cover-image { animation: none; transition: none; }
  .phrase-depth, .phrase-echo, .mobile-render .phrase-depth { animation: none; }
  .blob { animation: none; transition: none; }
  .line, .mobile-render .line { transition: none; }
}
</style>
