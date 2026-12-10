<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio } from '../lib/themeAnimation';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { text: string; time: number }[];
  active: number;
  time?: number;
  trackDuration?: number;
}>();
const canvas = ref<HTMLCanvasElement | null>(null);
const motion = window.matchMedia('(prefers-reduced-motion: reduce)');
const glyphs = Array.from('0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ&<>[]{}+*/?=:#_ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ');
const colors = [
  { head: '#c8fff0', trail: '#40dc9c' },
  { head: '#b8fff7', trail: '#24bdb4' },
  { head: '#e4ffbd', trail: '#77cf58' },
];

const current = computed(() => {
  if (props.backgroundOnly) return null;
  const line = props.lines[props.active];
  const time = props.time ?? line?.time ?? 0;
  if (!line || time < line.time || !line.text.trim()) return null;
  const end = props.lines[props.active + 1]?.time ?? (props.trackDuration || line.time + 5);
  const duration = Math.max(.12, end - line.time);
  const age = time - line.time;
  if (age >= duration) return null;
  return { line, age, duration, progress: age / duration };
});

const decoded = computed(() => {
  if (!current.value) return [];
  const { line, age, progress, duration } = current.value;
  const characters = Array.from(line.text);
  const entry = Math.min(.32, duration * .45);
  const tick = Math.floor(age * 26);
  return characters.map((letter, index) => {
    const locked = !letter.trim() || age >= entry * (.16 + .84 * (index + 1) / characters.length);
    return {
      letter,
      locked,
      code: glyphs[(tick * 23 + index * 19) % glyphs.length],
      fill: Math.min(1, Math.max(0, progress * characters.length - index)) * 100,
    };
  });
});

let departureId = 0;
const departures = ref<{ id: number; characters: string[] }[]>([]);

function finishDeparture(id: number): void {
  departures.value = departures.value.filter(departure => departure.id !== id);
}

watch(() => [current.value?.line, props.time] as const, ([line, time], [previousLine, previousTime]) => {
  if (line === previousLine) return;
  if (previousLine && time !== undefined && previousTime !== undefined && time > previousTime
    && time - previousTime < .45 && !motion.matches && !props.backgroundOnly) {
    departures.value = [...departures.value.slice(-2), { id: ++departureId, characters: Array.from(previousLine.text) }];
  } else departures.value = [];
});

interface Stream {
  x: number;
  y: number;
  speed: number;
  intensity: number;
  palette: number;
  sequence: Uint8Array;
  nextChange: number;
}

let streams: Stream[] = [];
let width = 0;
let height = 0;
let cell = 16;
let elapsed = 0;
let frame = 0;
let previous = 0;
let observer: ResizeObserver | undefined;

function randomGlyph(): number {
  return Math.floor(Math.random() * glyphs.length);
}

function makeStream(x: number, starting: boolean): Stream {
  const length = 11 + Math.floor(Math.random() * 19);
  const depth = Math.random();
  return {
    x,
    y: starting ? Math.random() * height * 1.4 - height * .25 : -cell * (1 + Math.random() * 24),
    speed: Math.max(13, cell) * (4.5 + depth * 10),
    intensity: .35 + depth * .65,
    palette: Math.floor(Math.random() * colors.length),
    sequence: Uint8Array.from({ length }, randomGlyph),
    nextChange: elapsed + Math.random() * .13,
  };
}

function schedule(): void {
  if (!frame && canvas.value) frame = requestAnimationFrame(draw);
}

function draw(now: number): void {
  frame = 0;
  const ink = canvas.value?.getContext('2d');
  if (!ink || !width || !height) return;
  const animate = !motion.matches && !document.hidden;
  if (animate && previous && now - previous < 30) {
    schedule();
    return;
  }
  const dt = animate && previous ? Math.min(.06, (now - previous) / 1000) : 0;
  previous = animate ? now : 0;
  elapsed += dt;

  ink.clearRect(0, 0, width, height);
  ink.font = `500 ${Math.round(cell * 1.24)}px Consolas, "MS Gothic", monospace`;
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';
  for (let index = 0; index < streams.length; index += 1) {
    let stream = streams[index];
    stream.y += stream.speed * dt;
    if (stream.y - stream.sequence.length * cell > height) {
      stream = streams[index] = makeStream(stream.x, false);
    }
    if (animate && elapsed >= stream.nextChange) {
      stream.sequence[0] = randomGlyph();
      stream.sequence[1 + Math.floor(Math.random() * (stream.sequence.length - 1))] = randomGlyph();
      stream.nextChange = elapsed + .045 + Math.random() * .085;
    }
    const palette = colors[stream.palette];
    ink.fillStyle = palette.trail;
    for (let tail = stream.sequence.length - 1; tail > 0; tail -= 1) {
      const y = stream.y - tail * cell;
      if (y < -cell || y > height + cell) continue;
      ink.globalAlpha = (1 - tail / stream.sequence.length) ** 1.75 * stream.intensity;
      ink.fillText(glyphs[stream.sequence[tail]], stream.x, y);
    }
    if (stream.y >= -cell && stream.y <= height + cell) {
      ink.globalAlpha = .75 + stream.intensity * .25;
      ink.fillStyle = palette.head;
      ink.fillText(glyphs[stream.sequence[0]], stream.x, stream.y);
    }
  }
  ink.globalAlpha = 1;
  if (animate) schedule();
}

function resize(): void {
  const element = canvas.value;
  if (!element) return;
  width = element.clientWidth;
  height = element.clientHeight;
  const dpr = themePixelRatio(width, height, isMobile);
  element.width = Math.round(width * dpr);
  element.height = Math.round(height * dpr);
  element.getContext('2d')?.setTransform(dpr, 0, 0, dpr, 0, 0);
  cell = Math.max(10, Math.min(18, Math.round(width / 112)));
  streams = Array.from({ length: Math.ceil(width / cell) }, (_, index) => makeStream((index + .5) * cell, true));
  schedule();
}

onMounted(() => {
  if (!canvas.value) return;
  observer = new ResizeObserver(resize);
  observer.observe(canvas.value);
  motion.addEventListener('change', schedule);
  document.addEventListener('visibilitychange', schedule);
  resize();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  motion.removeEventListener('change', schedule);
  document.removeEventListener('visibilitychange', schedule);
  cancelAnimationFrame(frame);
});
</script>

<template>
  <div class="theme-background-surface code-rain">
    <canvas ref="canvas" class="theme-native-background" aria-hidden="true" />
    <div v-if="current || departures.length" class="rain-lyrics">
      <div class="lyric-shade" aria-hidden="true"></div>
      <p v-for="departure in departures" :key="departure.id" class="rain-line rain-departure"
        aria-hidden="true" @animationend.self="finishDeparture(departure.id)">
        <span v-for="(letter, index) in departure.characters" :key="index" class="rain-character">
          <span class="rain-original">{{ letter }}</span>
          <span v-for="column in letter.trim() ? 3 : 0" :key="column" class="falling-strip"
            :style="{
              '--cut-left': `${(column - 1) * 100 / 3}%`,
              '--cut-right': `${(3 - column) * 100 / 3}%`,
              '--delay': `${((index * 17 + column * 43) % 150)}ms`,
              '--fall': `${70 + ((index * 31 + column * 23) % 130)}px`,
            }">
            <span class="strip-letter">{{ letter }}</span>
            <span class="strip-code">{{ glyphs[(departure.id * 13 + index * 11 + column * 7) % glyphs.length] }}</span>
          </span>
        </span>
      </p>
      <p v-if="current" :key="`${current.line.time}:${current.line.text}`" class="rain-line lyric-glow-line"
        role="button" tabindex="0" :data-lyric-seek="current.line.time" :aria-label="current.line.text">
        <span v-for="(character, index) in decoded" :key="index" class="rain-character" aria-hidden="true">
          <span class="rain-original">{{ character.letter }}</span>
          <span class="decoded-letter lyric-glow-glyph" :class="{ 'is-decoding': !character.locked }"
            :style="{ '--fill': `${character.fill}%`, '--lyric-glow-delay': `${Math.min(index * 45, 900)}ms` }">{{ character.letter }}</span>
          <span v-if="!character.locked" class="decoding-code">{{ character.code }}</span>
        </span>
      </p>
    </div>
  </div>
</template>

<style scoped>
.code-rain {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: radial-gradient(ellipse at 48% 35%, #071b16, #020809 72%, #010405);
}


.code-rain canvas {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}

.code-rain::after {
  position: absolute;
  inset: 0;
  background: radial-gradient(ellipse, transparent 50%, #01050477);
  pointer-events: none;
  content: '';
}

.rain-lyrics {
  position: absolute;
  z-index: 1;
  inset: 0;
  display: grid;
  place-items: center;
  pointer-events: none;
}

.lyric-shade {
  position: absolute;
  width: min(100%, 1100px);
  height: clamp(110px, 30vh, 320px);
  background: radial-gradient(ellipse, #020c0be8, #020c0b90 46%, transparent 73%);
}

.rain-line {
  position: relative;
  grid-area: 1 / 1;
  width: min(88%, 960px);
  margin: 0;
  text-align: center;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  line-height: 1.28;
  font-size: clamp(21px, 4.1vw, 54px);
  font-weight: 700;
}
.rain-line[data-lyric-seek] { pointer-events: auto; }

.rain-character {
  position: relative;
  display: inline-block;
  white-space: pre;
}

.rain-original { visibility: hidden; }
.decoded-letter, .decoding-code, .falling-strip, .strip-letter, .strip-code {
  position: absolute;
  inset: 0;
}

.decoded-letter {
  color: transparent;
  background: linear-gradient(90deg, #d6fff8 var(--fill), #71bf9d var(--fill));
  background-clip: text;
}

.decoded-letter.is-decoding { opacity: 0; }
.decoding-code, .strip-code {
  font-family: Consolas, "MS Gothic", monospace;
  font-weight: 500;
  color: #77ffd4;
  text-shadow: 0 0 .24em #27a880;
}

.rain-departure { animation: departure-end 1100ms linear both; }
.falling-strip {
  clip-path: inset(0 var(--cut-right) 0 var(--cut-left));
  animation: strip-fall 940ms cubic-bezier(.37, .02, .78, .78) var(--delay) both;
}

.strip-letter { color: #d6fff8; animation: strip-readout 940ms linear var(--delay) both; }
.strip-code { animation: strip-code 940ms linear var(--delay) both; }

@keyframes departure-end { from, 99% { opacity: 1; } to { opacity: 0; } }
@keyframes strip-fall {
  0% { opacity: .85; transform: translateY(0); }
  30% { opacity: .82; transform: translateY(calc(var(--fall) * .17)); }
  to { opacity: 0; transform: translateY(var(--fall)); }
}
@keyframes strip-readout { from, 13% { opacity: 1; } 42%, to { opacity: 0; } }
@keyframes strip-code { from, 12% { opacity: 0; } 44%, to { opacity: 1; } }

@media (prefers-reduced-motion: reduce) {
  .decoded-letter.is-decoding { opacity: 1; }
  .decoding-code, .rain-departure { display: none; }
}
</style>
