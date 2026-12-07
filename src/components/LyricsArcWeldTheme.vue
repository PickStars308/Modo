<script setup lang="ts">
import { computed, ref, shallowReactive, watch, watchPostEffect } from 'vue';
import WeldStrokeGlyph, { type WeldGlyph } from './WeldStrokeGlyph.vue';
import { latinWeldGlyphs } from '../lib/weldLatin';
import { isMobile } from '../lib/platform';

const props = defineProps<{
  lines: { text: string; time: number }[];
  active: number;
  time?: number;
  trackDuration?: number;
  backgroundOnly?: boolean;
}>();
const strokeData = shallowReactive(new Map<string, WeldGlyph | null>());
const pending = new Set<string>();
const scene = ref<HTMLDivElement | null>(null);
const reduceMotion = matchMedia('(prefers-reduced-motion: reduce)');

watch(() => props.backgroundOnly ? '' : props.lines.slice(Math.max(0, props.active), props.active + 3)
  .map(line => line.text).join(''), text => {
  for (const letter of new Set(Array.from(text))) {
    if (!/^\p{Script=Han}$/u.test(letter) || strokeData.has(letter) || pending.has(letter)) continue;
    pending.add(letter);
    void fetch(`https://cdn.jsdelivr.net/npm/hanzi-writer-data@2.0.1/${encodeURIComponent(letter)}.json`, {
      signal: AbortSignal.timeout(5000),
    }).then(async response => {
      if (response.ok) strokeData.set(letter, await response.json() as WeldGlyph);
      else if (response.status === 404) strokeData.set(letter, null);
    }).catch(() => {}).finally(() => { pending.delete(letter); });
  }
}, { immediate: true });

const activeLine = computed(() => {
  const line = props.lines[props.active];
  if (!line?.text.trim() || props.backgroundOnly) return null;
  const end = props.lines[props.active + 1]?.time ?? (props.trackDuration || line.time + 5);
  const duration = Math.max(.12, end - line.time);
  const letters = Array.from(line.text, letter => {
    const strokes = latinWeldGlyphs.get(letter) ?? strokeData.get(letter);
    return { letter, strokes, weight: letter.trim() ? Math.max(1, Math.sqrt(strokes?.strokes.length || 1)) : 0 };
  });
  const weight = letters.reduce((total, letter) => total + letter.weight, 0);
  const plateLead = props.active > 0 ? Math.min(.38, duration * .25) : 0;
  const unit = (duration - plateLead) * .86 / Math.max(1, weight);
  return { line, duration, letters, plateLead, unit, key: `${props.active}:${line.time}:${line.text}` };
});

const cue = computed(() => {
  if (!activeLine.value) return null;
  const { line, duration, letters, plateLead, unit, key } = activeLine.value;
  const age = (props.time ?? line.time) - line.time;
  if (age < 0 || age >= duration) return null;
  let position = 0;
  const beads = letters.map(({ letter, strokes, weight }) => {
    if (!weight) return { letter, welded: true, arc: false, heat: '0.000', progress: 0, strokes: undefined };
    const elapsed = age - plateLead - position;
    const step = unit * weight;
    position += step;
    const progress = Math.max(0, Math.min(1, elapsed / step));
    const cooling = Math.max(0, elapsed - step - .12);
    return { letter, strokes, progress, welded: elapsed >= 0, arc: elapsed >= 0 && elapsed < Math.min(.20, step),
      heat: (Math.max(0, 1 - cooling / 1.8) ** 1.3).toFixed(3) };
  });
  return { line, beads, key };
});

const sparks = Array.from({ length: isMobile ? 8 : 22 }, (_, index) => {
  const angle = (index * 2.39996) % (Math.PI * 2);
  const distance = 21 + index % 7 * 10;
  return { x: Math.cos(angle) * distance, y: Math.sin(angle) * distance - 10, delay: -(index % 8) * 11 };
});

const weldPointFrame = computed(() => {
  const current = cue.value;
  const index = current?.beads.findIndex(bead => bead.strokes
    ? bead.welded && bead.progress < 1
    : bead.arc) ?? -1;
  if (!current || index < 0) return '';
  const bead = current.beads[index];
  return `${current.key}:${index}:${bead.strokes ? bead.progress : 'arc'}`;
});

function trackWeldPoint(element: HTMLElement, tip: Element): void {
  const bounds = element.getBoundingClientRect();
  const point = tip.getBoundingClientRect();
  const follow = (center: number, position: number, extent: number) =>
    Math.max(-extent * .42, Math.min(extent * .42, (center - position) * .91));
  const x = follow(bounds.left + bounds.width / 2, point.left + point.width / 2, bounds.width);
  const y = follow(bounds.top + bounds.height / 2, point.top + point.height / 2, bounds.height);
  element.style.setProperty('--weld-camera-x', `${x.toFixed(2)}px`);
  element.style.setProperty('--weld-camera-y', `${y.toFixed(2)}px`);
}

function updateCamera(): void {
  if (isMobile) return;
  const element = scene.value;
  if (!weldPointFrame.value || !element || reduceMotion.matches) return;
  const tip = element.querySelector('.weld-cue:not(.weld-cue-leave-active, .weld-cue-enter-active) .weld-letter:not(.is-unwelded) :is(.stroke-tip, .arc-flash)');
  if (tip) trackWeldPoint(element, tip);
}

watchPostEffect(updateCamera);
</script>

<template>
  <div class="theme-background-surface absolute inset-0 overflow-hidden bg-[#14191c]" :class="{ 'mobile-render': isMobile }">
    <div ref="scene" class="weld-camera absolute inset-0">
      <div class="weld-table theme-native-background absolute inset-[-48%]" aria-hidden="true"></div>
      <Transition name="weld-cue" @after-enter="updateCamera">
        <div :key="cue?.key ?? 'blank'" class="weld-cue absolute inset-0 grid place-items-center">
          <div class="weld-plate weld-zone relative">
            <span v-for="corner in 4" :key="corner" class="plate-nut absolute" aria-hidden="true"></span>
            <p v-if="cue" class="weld-row m-0 text-center text-[clamp(42px,8.8vw,128px)] font-850 leading-[1.24] [overflow-wrap:anywhere]"
              :aria-label="cue.line.text">
              <span v-for="(bead, index) in cue.beads" :key="index" class="weld-letter relative"
                v-memo="[cue.key, bead.strokes, bead.welded, bead.arc, bead.heat, bead.progress]"
                :class="{ 'is-unwelded': !bead.welded, 'is-arcing': bead.arc, 'has-strokes': bead.strokes }"
                :style="{ '--heat': bead.heat }" aria-hidden="true">
                <WeldStrokeGlyph v-if="bead.strokes" :glyph="bead.strokes" :progress="bead.progress" :welded="bead.welded" />
                <template v-else>{{ bead.letter }}</template>
                <span v-if="bead.arc && !bead.strokes" class="arc-flash absolute pointer-events-none">
                  <i v-for="(spark, i) in sparks" :key="i" :style="{
                    '--spark-x': `${spark.x}px`, '--spark-y': `${spark.y}px`, '--spark-delay': `${spark.delay}ms`,
                  }"></i>
                </span>
              </span>
            </p>
          </div>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.weld-camera {
  transform: translate3d(var(--weld-camera-x, 0px), var(--weld-camera-y, 0px), 0);
  transition: transform 190ms cubic-bezier(.2, .72, .24, 1);
}
.weld-table {
  background:
    radial-gradient(ellipse at center, #32262124, #0c0907b5 67%),
    repeating-linear-gradient(1deg, #1b120d00 0 6px, #130e0b42 7px 8px, #7352421a 8px 11px),
    repeating-linear-gradient(0deg, #403229 0 68px, #17120e 69px 71px, #4d3b30 72px 132px);
}
.weld-zone {
  box-sizing: border-box;
  width: min(95%, 1320px);
  min-height: min(37vh, 290px);
  display: grid;
  align-content: center;
  padding: clamp(22px, 4vw, 58px) clamp(23px, 5vw, 74px);
}
.weld-plate {
  border: 1px solid #939b9d8c;
  border-right-color: #252b2d;
  border-bottom: 5px solid #171d20;
  border-radius: 5px;
  box-shadow: 2px 3px 0 #b0b3b249, 8px 19px 26px #060504c9, inset 0 0 22px #0c111a55;
  background:
    radial-gradient(ellipse at 50% 44%, #73777932, #14191ccc 80%),
    repeating-linear-gradient(0deg, #e2e4df09 0 1px, #060a0c30 1px 2px, transparent 2px 4px),
    repeating-linear-gradient(174deg, transparent 0 19px, #d2e0dd0a 20px, transparent 21px 43px),
    linear-gradient(128deg, #1d2529, #42484b 45%, #202629 79%);
}
.plate-nut {
  --nut-inset: clamp(9px, 1.6vw, 25px);
  width: clamp(17px, 2.6vw, 36px);
  aspect-ratio: 1;
  clip-path: polygon(24% 4%, 76% 4%, 100% 50%, 76% 96%, 24% 96%, 0 50%);
  background: conic-gradient(from 30deg, #9b9a91, #4c5050 60deg, #b0ae9f 120deg, #383a3c 180deg,
    #737876 240deg, #d2c6aa 300deg, #9b9a91);
}
.plate-nut::after {
  position: absolute;
  inset: 27%;
  border: 1px solid #171a1c;
  border-radius: 50%;
  background: repeating-linear-gradient(152deg, #0d0f10 0 2px, #64635a 2px 3px, #1d2021 3px 5px);
  box-shadow: inset 0 1px 3px 1px #090a0b, 0 1px #d0c6af;
  content: '';
}
.plate-nut:nth-child(1) { top: var(--nut-inset); left: var(--nut-inset); }
.plate-nut:nth-child(2) { top: var(--nut-inset); right: var(--nut-inset); transform: rotate(16deg); }
.plate-nut:nth-child(3) { bottom: var(--nut-inset); left: var(--nut-inset); transform: rotate(-12deg); }
.plate-nut:nth-child(4) { bottom: var(--nut-inset); right: var(--nut-inset); transform: rotate(8deg); }
.weld-row { white-space: pre-wrap; }
.weld-letter:not(.has-strokes) {
  color: color-mix(in srgb, #4d3b34, #ff2416 calc(var(--heat) * 100%));
  -webkit-text-stroke: .03em color-mix(in srgb, #96908a, #ff8a36 calc(var(--heat) * 100%));
  text-shadow:
    0 1px #1a1414, 0 -1px #a69a8d80,
    0 0 calc(var(--heat) * .26em) #ff7a30,
    0 0 calc(var(--heat) * .58em) color-mix(in srgb, transparent, #ff3b0c calc(var(--heat) * 88%));
}
.weld-letter.is-unwelded { visibility: hidden; }
.weld-letter.is-arcing:not(.has-strokes) {
  color: #fffceb;
  -webkit-text-stroke-color: #e4faff;
  text-shadow: 0 0 .15em #fff, 0 0 .4em #85d7ff, 0 0 .75em #ff6827;
}
.arc-flash {
  left: 73%;
  top: 65%;
  width: .11em;
  height: .11em;
  border-radius: 50%;
  background: #f5fdff;
  box-shadow: 0 0 .22em .07em #ecf9ff, 0 0 .6em .22em #60affc, 0 0 .9em .34em #f0792d85;
}
.arc-flash i {
  position: absolute;
  width: 5px;
  height: 1px;
  border-radius: 100%;
  background: #fff4d1;
  box-shadow: 0 0 4px #ff7625;
  animation: weld-spark 210ms ease-out var(--spark-delay) both;
}
@keyframes weld-spark {
  from { opacity: 1; transform: translate(0, 0) scaleX(.7); }
  to { opacity: 0; transform: translate(var(--spark-x), var(--spark-y)) scaleX(2.2); }
}
.weld-cue-enter-active { animation: plate-deliver 380ms cubic-bezier(.18, .72, .28, 1) both; }
.weld-cue-leave-active { animation: plate-remove 370ms cubic-bezier(.62, .09, .80, .55) both; }
.weld-cue-leave-active .arc-flash,
.weld-cue-leave-active :deep(.stroke-tip) { display: none; }
@keyframes plate-deliver {
  from { transform: translate(115%, 2%) rotate(4deg); }
  to { transform: translate(0, 0) rotate(0); }
}
@keyframes plate-remove {
  from { transform: translate(0, 0) rotate(0); }
  to { transform: translate(-115%, 3%) rotate(-5deg); }
}
.mobile-render .weld-letter:not(.has-strokes) { text-shadow: 0 1px #1a1414, 0 0 calc(var(--heat) * .19em) #ff7a30; }
.mobile-render .weld-letter.is-arcing:not(.has-strokes) { text-shadow: 0 0 .23em #85d7ff; }
.mobile-render .arc-flash { box-shadow: 0 0 .26em .1em #8bcfff; }
.mobile-render .arc-flash i { box-shadow: none; }
@media (prefers-reduced-motion: reduce) {
  .weld-camera { transform: none; transition: none; }
  .weld-letter.is-unwelded { visibility: visible; }
  .weld-letter { --heat: 0 !important; }
  .weld-letter.is-arcing, .mobile-render .weld-letter.is-arcing:not(.has-strokes) {
    color: #4d3b34; -webkit-text-stroke-color: #96908a; text-shadow: 0 1px #1a1414;
  }
  .arc-flash { display: none; }
  .weld-cue-enter-active, .weld-cue-leave-active { animation: none; }
}
</style>
