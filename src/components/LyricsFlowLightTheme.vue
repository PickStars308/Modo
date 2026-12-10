<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isLowPowerDevice } from '../lib/themeAnimation';
import ClassicLyrics from './ClassicLyrics.vue';
import ClockLyrics from './ClockLyrics.vue';
import KineticLyrics from './KineticLyrics.vue';
import type { FlowLyricStyle } from '../lib/lyricTheme';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  time?: number;
  lyricStyle?: FlowLyricStyle;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const canvas = ref<HTMLCanvasElement | null>(null);
const rowWidth = ref(12);
// Must match the row's gap-[.6em] utility; the flex gap widens a row beyond its glyph widths.
const glyphGap = .6;
const measureContext = document.createElement('canvas').getContext('2d');
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const activeLine = computed(() => props.lines[props.active]);
function random(seed: number): number {
  const value = Math.sin(seed * 78.233 + 19.71) * 43758.5453;
  return value - Math.floor(value);
}

const lyricRows = computed(() => {
  const text = activeLine.value?.text.trim() ?? '';
  const tokens = text.match(/[\p{Script=Latin}\p{N}]+(?:[’'-][\p{Script=Latin}\p{N}]+)*|\s+|\S/gu) ?? [];
  const rows: { start: number; characters: string[]; width: number }[] = [];
  const measure = (characters: string) => measureContext
    ? measureContext.measureText(characters).width / 100
    : Array.from(characters).length;
  let index = 0;
  let space = '';
  let row: (typeof rows)[number] | undefined;
  for (const token of tokens) {
    if (/^\s/u.test(token)) {
      space = ' ';
      continue;
    }
    let width = measure(space + token);
    if (!row || (row.width + width > rowWidth.value && !/^[,.!?;:，。！？；：、）》】]/u.test(token))) {
      row = { start: index, characters: [], width: 0 };
      rows.push(row);
      space = '';
      width = measure(token);
    }
    if (space && row.characters.length) row.characters[row.characters.length - 1] += space;
    const glyphs = Array.from(token);
    row.characters.push(...glyphs);
    row.width += width + glyphGap * glyphs.length;
    index += glyphs.length;
    space = '';
  }
  return rows.map(row => ({
    start: row.start,
    scale: Math.min(1, rowWidth.value / row.width),
    glyphs: row.characters.map((character, index) => {
      const key = (props.active + 1) * 83 + (row.start + index) * 17 + (character.codePointAt(0) ?? 0);
      return {
        character,
        variant: Math.floor(random(key + 5) * 5),
        direction: random(key + 7) < .5 ? -1 : 1,
        tilt: (random(key + 11) * 2 - 1) * 10,
        float: (random(key + 13) * 2 - 1) * 0.60,
      };
    }),
  }));
});

const lyricTiming = computed(() => {
  const line = activeLine.value;
  const rows = lyricRows.value;
  if (!line || !rows.length) return null;
  const last = rows[rows.length - 1];
  const count = last.start + last.glyphs.length;
  const next = props.lines[props.active + 1];
  const gap = next ? next.time - line.time : count * .28 + .4;
  const duration = Math.min(8, Math.max(.15, gap));
  const entrance = Math.min(.7, Math.max(.32, duration / count * 1.8), duration);
  const step = Math.max(.001, (duration - entrance * .7) / count);
  const elapsed = (props.time ?? line.time) - line.time;
  return { count, entrance, step, elapsed };
});

const lyricPulse = computed(() => {
  const timing = lyricTiming.value;
  if (!timing || props.time === undefined) return 0;
  let pulse = 0;
  for (const row of lyricRows.value) {
    const age = timing.elapsed - row.start * timing.step;
    if (age >= 0 && age < .85) {
      pulse += Math.sin(age / .85 * Math.PI) * Math.exp(-age * 2.8);
    }
  }
  return Math.min(1, pulse * 2.1);
});

const lyricLayout = computed(() => {
  const timing = lyricTiming.value;
  if (!timing) return [];
  const rows = lyricRows.value;
  const { count, entrance, step, elapsed } = timing;
  const current = Math.max(0, Math.min(count - 1, Math.floor(elapsed / step)));
  const activeRow = rows.findIndex(row => current < row.start + row.glyphs.length);
  const rowCount = rows.length;
  const center = rowCount <= 2 ? (rowCount - 1) / 2 : activeRow;
  const groups = rows.map(group => {
    return {
      ...group,
      glyphs: group.glyphs.map((glyph, glyphIndex) => {
        const age = elapsed - (group.start + glyphIndex) * step;
        const progress = Math.max(0, Math.min(1, age / entrance));
        const rest = 1 - progress;
        const recoil = Math.sin(progress * Math.PI * 3.1) * rest;
        let x = 0;
        let y = glyph.float;
        let scale = 1;
        let angle = glyph.tilt;
        switch (glyph.variant) {
          case 0: // Fly in sideways and bank into position.
            x += glyph.direction * 4.2 * rest ** 2;
            y -= .24 * rest;
            angle += glyph.direction * 31 * rest ** 2;
            break;
          case 1: // Fall and bounce above the baseline.
            y -= 2.15 * rest ** 3 + Math.abs(recoil) * .65;
            scale *= 1 + recoil * .15;
            break;
          case 2: // Stamp down with a quick overshoot.
            y -= .42 * rest;
            scale *= 1 + rest ** 3 * 1.8 + recoil * .3;
            break;
          case 3: // Spin in from below.
            y += 1.45 * rest ** 2;
            angle += glyph.direction * 240 * rest ** 2;
            scale *= 1 - rest * .66;
            break;
          case 4: // Spring out from a point.
            x += glyph.direction * .5 * rest;
            scale *= 1 - rest * .86 + recoil * .95;
            break;
        }
        return {
          ...glyph, x, y, scale, angle,
          glowIndex: group.start + glyphIndex,
          opacity: age < 0 ? 0 : Math.min(1, .5 + progress * 4),
          ripple: age < 0 ? 0 : Math.min(1, age / Math.max(.3, entrance * .92)),
        };
      }),
    };
  });
  return Array.from({ length: rowCount }, (_, index) => ({
    position: index - center,
    visible: Math.abs(index - center) <= 1,
    glyphs: groups[index].glyphs,
    scale: groups[index].scale,
  }));
});
let pixels: ImageData | undefined;
let frame = 0;
let last = 0;
let lyricMomentum = 0;
let previousPlaybackTime: number | undefined;
let playbackMovedAt = -Infinity;
let time = 0;
type Color = [number, number, number];
const defaultPigments: Color[] = [
  [13, 21, 33], [27, 47, 69], [17, 43, 52], [35, 34, 53], [13, 24, 38],
];
const paletteFadeMs = 1200;
const pigmentPositions = [
  { x: -.43, y: -.16, phase: .3 },
  { x: .31, y: -.18, phase: 1.8 },
  { x: .44, y: .29, phase: 3.5 },
  { x: -.37, y: .28, phase: 4.4 },
  { x: .07, y: .29, phase: 5.7 },
];
let paletteDirty = true;
let displayedColors = defaultPigments;
let startColors = displayedColors;
let targetColors = displayedColors;
let paletteChangedAt = -Infinity;

function fadeToPalette(colors: Color[]): void {
  startColors = displayedColors;
  targetColors = colors.length ? pigmentPositions.map((_, index) => colors[index % colors.length]) : defaultPigments;
  paletteChangedAt = performance.now();
  paletteDirty = true;
}

watch(() => props.cover, (source, _, onCleanup) => {
  if (!source) {
    if (targetColors !== defaultPigments) fadeToPalette([]);
    return;
  }
  const image = new Image();
  image.crossOrigin = 'anonymous';
  onCleanup(() => { image.onload = image.onerror = null; });
  image.onerror = () => fadeToPalette([]);
  image.onload = () => {
    const sample = document.createElement('canvas');
    sample.width = sample.height = 48;
    const context = sample.getContext('2d', { willReadFrequently: true });
    if (!context) {
      fadeToPalette([]);
      return;
    }
    try {
      context.drawImage(image, 0, 0, 48, 48);
      const data = context.getImageData(0, 0, 48, 48).data;
      const buckets = new Map<number, { sums: Color; count: number }>();
      for (let index = 0; index < data.length; index += 4) {
        if (data[index + 3] < 128) continue;
        const red = data[index], green = data[index + 1], blue = data[index + 2];
        const key = (red >> 5) * 64 + (green >> 5) * 8 + (blue >> 5);
        const bucket = buckets.get(key) ?? { sums: [0, 0, 0] as Color, count: 0 };
        bucket.sums[0] += red;
        bucket.sums[1] += green;
        bucket.sums[2] += blue;
        bucket.count++;
        buckets.set(key, bucket);
      }
      const colors = [...buckets.values()].sort((a, b) => b.count - a.count)
        .map(bucket => bucket.sums.map(channel => Math.round(channel / bucket.count)) as Color);
      const nonWhite = colors.filter(color => Math.min(...color) < 225);
      const chosen: Color[] = [];
      const candidates = nonWhite.length ? nonWhite : colors;
      const dark = candidates.filter(color => Math.max(...color) <= 125);
      for (const sample of [...dark, ...candidates]) {
        const scale = Math.min(1, 125 / Math.max(1, ...sample));
        const color = sample.map(channel => Math.round(channel * scale)) as Color;
        if (chosen.every(previous => Math.hypot(
          previous[0] - color[0], previous[1] - color[1], previous[2] - color[2],
        ) >= 22)) chosen.push(color);
        if (chosen.length === pigmentPositions.length) break;
      }
      fadeToPalette(chosen);
    } catch {
      fadeToPalette([]);
    }
  };
  image.src = source;
}, { immediate: true });

function draw(now: number): void {
  frame = 0;
  if (document.hidden) { last = 0; frame = requestAnimationFrame(draw); return; }
  if (now - last < (isLowPowerDevice() ? 52 : 40)) { frame = requestAnimationFrame(draw); return; }
  const target = canvas.value;
  const context = target?.getContext('2d', { alpha: false });
  if (!target || !context || !target.clientWidth || !target.clientHeight) return;
  if (measureContext && !last) measureContext.font = `650 100px ${getComputedStyle(target).fontFamily}`;
  const fontSize = Math.min(66, Math.max(24, Math.min(window.innerWidth * .057, window.innerHeight * .08)));
  rowWidth.value = Math.max(3, (Math.min(target.clientWidth * .84, 800) - 32) / fontSize);
  const aspect = target.clientWidth / target.clientHeight;
  const width = Math.max(1, Math.round(192 * Math.min(1, aspect)));
  const height = Math.max(1, Math.round(192 / Math.max(1, aspect)));
  const resized = !pixels || pixels.width !== width || pixels.height !== height;
  if (reducedMotion.matches && !resized && !paletteDirty) { last = now; return; }
  if (!pixels || resized) {
    target.width = width;
    target.height = height;
    pixels = context.createImageData(width, height);
  }
  const elapsed = last ? Math.min(80, now - last) : 40;
  last = now;
  if (props.time !== previousPlaybackTime) {
    previousPlaybackTime = props.time;
    playbackMovedAt = now;
  }
  const incomingPulse = now - playbackMovedAt < 180 ? lyricPulse.value : 0;
  lyricMomentum += (incomingPulse - lyricMomentum) * (1 - Math.exp(-elapsed / 120));
  if (!reducedMotion.matches) time += elapsed * .001 * (1 + lyricMomentum * .28);

  const flow = time * .46;
  const strength = .24;
  const progress = Math.max(0, Math.min(1, (now - paletteChangedAt) / paletteFadeMs));
  const blend = progress * progress * (3 - 2 * progress);
  displayedColors = progress === 1 ? targetColors : targetColors.map((targetColor, index) =>
    targetColor.map((channel, component) =>
      startColors[index][component] + (channel - startColors[index][component]) * blend,
    ) as Color,
  );
  const sources = pigmentPositions.map((position, index) => {
    const [red, green, blue] = displayedColors[index];
    return {
      red, green, blue,
      x: position.x + .24 * Math.sin(flow * .66 + position.phase),
      y: position.y + .17 * Math.cos(flow * .87 + position.phase),
    };
  });
  const base = displayedColors[0].map(channel => 9 + channel * .2);
  const data = pixels.data;
  for (let row = 0; row < height; row++) {
    const y = (row + .5) / height - .5;
    for (let column = 0; column < width; column++) {
      const x = (column + .5) / width - .5;
      // Crossing currents curl locally without rotating the entire field around a center.
      const currentX = x + Math.sin(y * 7.5 + flow) * strength;
      const currentY = y + Math.sin(currentX * 8 - flow * .92) * strength;
      const u = currentX + .14 * Math.sin(currentY * 12 + currentX * 3 - flow * .72);
      const v = currentY + .11 * Math.sin(u * 12 - currentY * 3 + flow * 1.16);
      let density = 0;
      let red = 0;
      let green = 0;
      let blue = 0;
      for (const source of sources) {
        const pigment = Math.exp(-((u - source.x) ** 2 * 15 + (v - source.y) ** 2 * 12));
        density += pigment;
        red += source.red * pigment;
        green += source.green * pigment;
        blue += source.blue * pigment;
      }
      const tint = (1 - Math.exp(-density * 1.75)) * .93;
      const mix = tint / Math.max(.001, density);
      const index = (row * width + column) * 4;
      data[index] = base[0] * (1 - tint) + red * mix;
      data[index + 1] = base[1] * (1 - tint) + green * mix;
      data[index + 2] = base[2] * (1 - tint) + blue * mix;
      data[index + 3] = 255;
    }
  }
  context.putImageData(pixels, 0, 0);
  paletteDirty = progress < 1;
  if (!reducedMotion.matches || paletteDirty) frame = requestAnimationFrame(draw);
}
onMounted(() => { frame = requestAnimationFrame(draw); });
onBeforeUnmount(() => cancelAnimationFrame(frame));
</script>

<template>
  <div class="flow-light-theme theme-background-surface">
    <canvas ref="canvas" class="flow-light-field theme-native-background" aria-hidden="true"></canvas>
    <template v-if="!backgroundOnly">
    <ClassicLyrics v-if="lyricStyle === 'classic'" :lines="lines" :active="active" @seek="emit('seek', $event)" />
    <ClockLyrics v-else-if="lyricStyle === 'clock'" :lines="lines" :active="active"
      :cover="cover" :title="title" :artist="artist" @seek="emit('seek', $event)" />
    <KineticLyrics v-else-if="lyricStyle === 'kinetic'" :lines="lines" :active="active" @seek="emit('seek', $event)" />
    <div v-else class="flow-lyric-stage">
      <Transition name="flow-lyric" mode="out-in">
        <button
          v-if="activeLine"
          :key="active"
          type="button"
          class="flow-lyric-text text-[clamp(32px,min(7.6vw,10.6vh),110px)]"
          :aria-label="activeLine.text"
          @click="emit('seek', activeLine.time)"
          @keydown.enter.prevent="emit('seek', activeLine.time)"
        >
          <span
            v-for="(row, rowIndex) in lyricLayout"
            :key="rowIndex"
            aria-hidden="true"
            class="flow-lyric-row lyric-glow-line gap-[.5em]"
            :style="{
              '--row-y': row.position * 2.5 + 'em',
              '--row-scale': row.scale,
              opacity: row.visible ? 1 : 0,
            }"
          >
            <span
              v-for="(glyph, index) in row.glyphs"
              :key="index"
              class="flow-lyric-character relative"
              :style="{
                '--glyph-x': glyph.x + 'em',
                '--glyph-y': glyph.y + 'em',
                '--glyph-angle': glyph.angle + 'deg',
                '--glyph-scale': glyph.scale,
                opacity: glyph.opacity,
              }"
            ><span class="lyric-glow-glyph" :style="{ '--lyric-glow-delay': Math.min(glyph.glowIndex * 55, 2400) + 'ms' }">{{ glyph.character }}</span><span v-if="glyph.ripple > 0 && glyph.ripple < 1" aria-hidden="true"
              class="pointer-events-none absolute left-1/2 top-1/2 rounded-full border-solid border-white motion-reduce:hidden"
              :style="{
                width: '2em',
                height: '2em',
                margin: '-1em 0 0 -1em',
                borderWidth: '.06em',
                borderColor: `rgb(255 255 255 / ${(1 - glyph.ripple) * .6})`,
                boxShadow: `0 0 .7em rgb(190 215 255 / ${(1 - glyph.ripple) * .5})`,
                transform: `scale(${.28 + glyph.ripple * 1.85})`,
                opacity: 1 - glyph.ripple,
              }"></span></span>
          </span>
        </button>
      </Transition>
    </div>
    </template>
  </div>
</template>

<style scoped>
.flow-light-theme {
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  isolation: isolate;
  background: #0b1018;
}
.flow-light-field, .flow-lyric-stage { position: absolute; inset: 0; }
.flow-light-field { width: 100%; height: 100%; pointer-events: none; }
.flow-lyric-stage { display: grid; place-items: center; pointer-events: none; }
.flow-lyric-text {
  position: relative;
  width: min(84%, 800px);
  height: min(58%, 440px);
  border: 0;
  padding: 12px 16px;
  color: #fff;
  background: transparent;
  font-weight: 650;
  line-height: 1.3;
  text-align: center;
  text-shadow: 0 1px 8px #09080ec0;
  pointer-events: auto;
  cursor: pointer;
}
.flow-lyric-enter-active, .flow-lyric-leave-active { transition: opacity 160ms ease, transform 160ms ease; }
.flow-lyric-leave-active { pointer-events: none; }
.flow-lyric-row {
  position: absolute;
  left: 50%;
  top: 50%;
  display: flex;
  align-items: baseline;
  width: max-content;
  transform: translate(-50%, calc(-50% + var(--row-y))) scale(var(--row-scale));
  transition: transform 220ms cubic-bezier(.22, 1, .36, 1), opacity 180ms ease;
}
.flow-lyric-character {
  display: inline-block;
  white-space: pre;
  transform-origin: center 76%;
  transform: translate(var(--glyph-x), var(--glyph-y)) rotate(var(--glyph-angle)) scale(var(--glyph-scale));
  transition: transform 58ms linear, opacity 58ms linear;
}
.flow-lyric-enter-from { opacity: 0; transform: translateY(7px); }
.flow-lyric-leave-to { opacity: 0; transform: translateY(-5px); }
@media (prefers-reduced-motion: reduce) {
  .flow-lyric-enter-active, .flow-lyric-leave-active { transition: none; }
  .flow-lyric-row { transition: none; }
  .flow-lyric-character { transform: none; transition: none; }
}
</style>
