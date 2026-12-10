<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio } from '../lib/themeAnimation';

const props = defineProps<{
  lines: { text: string; time: number }[];
  active: number;
  time?: number;
  trackDuration?: number;
  playing?: boolean;
  backgroundOnly?: boolean;
}>();
const canvas = ref<HTMLCanvasElement | null>(null);
const lyricStage = ref<HTMLDivElement | null>(null);
const lyricText = ref<HTMLSpanElement | null>(null);
const motion = window.matchMedia('(prefers-reduced-motion: reduce)');
const reducedMotion = ref(motion.matches);
const horizonRatio = .55;

const current = computed(() => {
  const line = props.lines[props.active];
  const time = props.time ?? line?.time ?? 0;
  if (!line || time < line.time) return null;
  const end = props.lines[props.active + 1]?.time ?? (props.trackDuration || line.time + 5);
  return { line, end: Math.max(line.time + .15, end) };
});
const progress = computed(() => {
  if (!current.value) return 0;
  const { line, end } = current.value;
  return Math.min(1, Math.max(0, ((props.time ?? line.time) - line.time) / (end - line.time)));
});
const visibleLine = computed(() => progress.value < 1 ? current.value?.line : undefined);
let burstId = 0;
type LyricBurst = {
  id: number;
  particles: { x: number; y: number; dx: number; dy: number; bend: number; size: number; delay: number; color: string }[];
};
const bursts = ref<LyricBurst[]>([]);

function finishBurst(id: number): void {
  bursts.value = bursts.value.filter(burst => burst.id !== id);
}

function disperse(): void {
  const element = lyricText.value;
  const text = element?.firstChild;
  const stage = lyricStage.value;
  if (reducedMotion.value || !stage || !element || !text?.textContent) return;
  const bounds = stage.getBoundingClientRect();
  const textBounds = element.parentElement?.getBoundingClientRect() ?? element.getBoundingClientRect();
  if (!textBounds.width || !textBounds.height) return;
  const mask = document.createElement('canvas');
  mask.width = Math.ceil(textBounds.width);
  mask.height = Math.ceil(textBounds.height);
  const ink = mask.getContext('2d', { willReadFrequently: true });
  if (!ink) return;
  const font = getComputedStyle(element);
  ink.font = `${font.fontWeight} ${font.fontSize} ${font.fontFamily}`;
  ink.textBaseline = 'middle';
  ink.textAlign = 'center';
  const range = document.createRange();
  const rows = new Map<number, { text: string; left: number; right: number; y: number }>();
  let start = 0;
  for (const glyph of text.textContent) {
    const end = start + glyph.length;
    range.setStart(text, start);
    range.setEnd(text, end);
    start = end;
    const rect = range.getBoundingClientRect();
    if (!rect.width) continue;
    const key = Math.round(rect.top);
    const row = rows.get(key);
    if (row) {
      row.text += glyph;
      row.left = Math.min(row.left, rect.left);
      row.right = Math.max(row.right, rect.right);
    } else rows.set(key, { text: glyph, left: rect.left, right: rect.right, y: rect.top + rect.height / 2 });
  }
  for (const row of rows.values()) {
    ink.fillText(
      row.text, (row.left + row.right) / 2 - textBounds.left, row.y - textBounds.top, row.right - row.left,
    );
  }
  const pixels = ink.getImageData(0, 0, mask.width, mask.height).data;
  let painted = 0;
  for (let index = 3; index < pixels.length; index += 4) {
    if (pixels[index] > 96) painted += 1;
  }
  const step = Math.max(2, Math.ceil(Math.sqrt(painted / 750)));
  const particles: LyricBurst['particles'] = [];
  for (let row = 0; row < mask.height; row += step) {
    for (let column = 0; column < mask.width; column += step) {
      if (pixels[(row * mask.width + column) * 4 + 3] <= 96) continue;
      const variation = (column * 13 + row * 19) % 37 / 36;
      const angle = (particles.length + burstId * .7) * 2.39996;
      const distance = 28 + variation * Math.min(bounds.width * .21, 180);
      particles.push({
        x: textBounds.left - bounds.left + column,
        y: textBounds.top - bounds.top + row,
        dx: Math.cos(angle) * distance,
        dy: Math.sin(angle) * distance,
        bend: (variation - .5) * 56,
        size: 1.15 + variation * 1.85,
        delay: variation * 110,
        color: ['#a8faff', '#ff78ce', '#fff0bc'][(column + row) % 3],
      });
    }
  }
  if (particles.length) bursts.value = [...bursts.value.slice(-5), { id: ++burstId, particles }];
}

watch(() => [visibleLine.value, props.time] as const, ([line, time], [previousLine, previousTime]) => {
  if (previousLine && line !== previousLine && time !== undefined && previousTime !== undefined
    && time > previousTime && time - previousTime < .45) disperse();
  else if (line !== previousLine) bursts.value = [];
});
let observer: ResizeObserver | undefined;
let frame = 0;
let previous = 0;
let travel = 0;
let width = 0;
let height = 0;

function paintSky(ink: CanvasRenderingContext2D, horizon: number, unit: number): void {
  const sky = ink.createLinearGradient(0, 0, 0, horizon);
  sky.addColorStop(0, '#06324f');
  sky.addColorStop(.42, '#137c9a');
  sky.addColorStop(.69, '#39b4bb');
  sky.addColorStop(1, '#ef4d9b');
  ink.fillStyle = sky;
  ink.fillRect(0, 0, width, horizon + 1);

  const x = width * .5;
  const y = horizon - 94 * unit;
  const radius = 111 * unit;
  const aura = ink.createRadialGradient(x, y, radius * .4, x, y, radius * 1.65);
  aura.addColorStop(0, '#ffb04988');
  aura.addColorStop(.6, '#ff428977');
  aura.addColorStop(1, '#ff3caf00');
  ink.fillStyle = aura;
  ink.fillRect(x - radius * 1.7, y - radius * 1.7, radius * 3.4, radius * 3.4);

  ink.save();
  ink.beginPath();
  ink.arc(x, y, radius, 0, Math.PI * 2);
  ink.clip();
  const sunset = ink.createLinearGradient(0, y - radius, 0, y + radius);
  sunset.addColorStop(0, '#fff1a3');
  sunset.addColorStop(.46, '#ff9a56');
  sunset.addColorStop(.78, '#ff3b91');
  sunset.addColorStop(1, '#b52094');
  ink.fillStyle = sunset;
  ink.fillRect(x - radius, y - radius, radius * 2, radius * 1.14);
  for (let band = 0; band < 7; band += 1) {
    ink.fillRect(x - radius, y + (20 + band * 13) * unit, radius * 2, (10 - band * .95) * unit);
  }
  ink.restore();

  ink.save();
  ink.translate(0, horizon);
  ink.scale(width, unit);
  ink.fillStyle = '#2c1846';
  ink.fill(new Path2D('M0 2V-41L.07-29 .14-51 .23-22 .31-35 .38-14 .44-22 .50-8 .59-15 .68-32 .76-20 .88-55 1-29V2Z'));
  ink.fillStyle = '#140f29';
  ink.fill(new Path2D('M0 3V-19L.09-12 .17-23 .28-11 .39-10 .48-3 .60-4 .70-15 .81-8 .90-17 1-11V3Z'));
  ink.restore();
}

function paintRoad(ink: CanvasRenderingContext2D, horizon: number): void {
  const ground = ink.createLinearGradient(0, horizon, 0, height);
  ground.addColorStop(0, '#301344');
  ground.addColorStop(.55, '#140c2e');
  ground.addColorStop(1, '#070815');
  ink.fillStyle = ground;
  ink.fillRect(0, horizon, width, height - horizon);
  ink.strokeStyle = '#c343e5';
  ink.lineWidth = 1;
  ink.globalAlpha = .46;
  ink.beginPath();
  for (let column = -12; column <= 12; column += 1) {
    ink.moveTo(width * .5 + column * width * .009, horizon);
    ink.lineTo(width * .5 + column * width * .15, height);
  }
  for (let row = 0; row < 18; row += 1) {
    const depth = (row + travel % 1) / 18;
    const y = horizon + depth ** 2.8 * (height - horizon);
    ink.moveTo(0, y);
    ink.lineTo(width, y);
  }
  ink.stroke();
  ink.globalAlpha = 1;
  ink.strokeStyle = '#ff63c5';
  ink.beginPath();
  ink.moveTo(0, horizon);
  ink.lineTo(width, horizon);
  ink.stroke();
}

function paintPalm(ink: CanvasRenderingContext2D, x: number, y: number, scale: number): void {
  ink.save();
  ink.translate(x, y);
  ink.scale(scale, Math.abs(scale));
  ink.fillStyle = '#090c20';
  ink.fill(new Path2D('M-9 0Q-13-92 22-160Q-4-133-19-3Z'));
  const leaves = [
    [-1.18, 51], [-.76, 65], [-.38, 78], [.05, 87],
    [.41, 81], [.79, 66], [1.1, 52], [2.37, 61], [2.8, 74], [3.22, 79], [3.59, 64], [4, 45],
  ];
  for (const [angle, length] of leaves) {
    ink.save();
    ink.translate(21, -158);
    ink.rotate(angle);
    ink.beginPath();
    ink.moveTo(0, 0);
    ink.quadraticCurveTo(length * .58, -27, length, 13);
    ink.lineTo(length * .75, 3);
    ink.lineTo(length * .78, 10);
    ink.lineTo(length * .55, -1);
    ink.lineTo(length * .59, 7);
    ink.quadraticCurveTo(length * .25, -4, 0, 3);
    ink.fill();
    ink.restore();
  }
  ink.restore();
}

function paintRoadside(ink: CanvasRenderingContext2D, horizon: number, unit: number): void {
  const spacing = 4;
  const rows = 5;
  const phase = (travel % spacing) / spacing;
  ink.save();
  for (let row = 0; row < rows; row += 1) {
    for (const side of [-1, 1]) {
      const depth = ((row + phase + (side === 1 ? .44 : 0)) % rows) / rows;
      const perspective = depth ** 2.8;
      const x = width * (.5 + side * (.07 + perspective * .80));
      const y = horizon + perspective * (height - horizon);
      const scale = unit * (.08 + perspective * 2.8);
      ink.globalAlpha = Math.min(1, depth * 9, (1 - depth) * 14);
      paintPalm(ink, x, y, side === 1 ? -scale : scale);
    }
  }
  ink.restore();
}

function schedule(): void {
  if (!frame && canvas.value) frame = requestAnimationFrame(draw);
}

function draw(now: number): void {
  frame = 0;
  const ink = canvas.value?.getContext('2d');
  if (!ink || !width || !height) return;
  const animated = props.playing && !props.backgroundOnly && !reducedMotion.value;
  if (animated && previous) travel += Math.min(.05, (now - previous) / 1000) * 5.5;
  previous = animated ? now : 0;
  const unit = Math.min(width / 850, height / 570);
  const horizon = height * horizonRatio;
  paintSky(ink, horizon, unit);
  paintRoad(ink, horizon);
  paintRoadside(ink, horizon, unit);
  if (animated) schedule();
}

function resize(): void {
  const element = canvas.value;
  if (!element) return;
  ({ width, height } = element.getBoundingClientRect());
  const dpr = themePixelRatio(width, height, isMobile);
  element.width = Math.round(width * dpr);
  element.height = Math.round(height * dpr);
  element.getContext('2d')?.setTransform(dpr, 0, 0, dpr, 0, 0);
  schedule();
}

function updateMotion(): void {
  reducedMotion.value = motion.matches;
  schedule();
}

watch(() => [props.playing, props.backgroundOnly], schedule);
onMounted(() => {
  if (!canvas.value) return;
  observer = new ResizeObserver(resize);
  observer.observe(canvas.value);
  motion.addEventListener('change', updateMotion);
  resize();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  motion.removeEventListener('change', updateMotion);
  cancelAnimationFrame(frame);
});
</script>

<template>
  <div class="retro-future theme-background-surface" :class="{ 'is-driving': playing && !backgroundOnly }">
    <div class="outside-view theme-native-background" aria-hidden="true">
      <canvas ref="canvas" />
      <div class="windshield-glass"></div>
    </div>
    <div v-if="!backgroundOnly" ref="lyricStage" class="road-lyrics">
      <p v-if="visibleLine" :key="visibleLine.time" class="road-lyric pointer-events-auto"
        role="button" tabindex="0" :data-lyric-seek="visibleLine.time"
        :style="{ '--lyric-progress': `${progress * 100}%` }">
        <span ref="lyricText">{{ visibleLine.text }}</span>
        <span class="lyric-fill" aria-hidden="true">{{ visibleLine.text }}</span>
      </p>
      <div v-for="burst in bursts" :key="burst.id" class="lyric-burst" aria-hidden="true"
        @animationend.self="finishBurst(burst.id)">
        <i v-for="(particle, index) in burst.particles" :key="index" :style="{
          left: `${particle.x}px`, top: `${particle.y}px`, color: particle.color,
          '--dx': `${particle.dx}px`, '--dy': `${particle.dy}px`, '--bend': `${particle.bend}px`,
          '--particle-size': `${particle.size}px`, '--delay': `${particle.delay}ms`,
        }"></i>
      </div>
    </div>
    <div class="cockpit theme-native-background" aria-hidden="true">
      <div class="windshield-pillar pillar-left"></div>
      <div class="windshield-pillar pillar-right"></div>
      <div class="windshield-header"></div>
      <div class="rearview-mirror"></div>
      <div class="windshield-seal"></div>
      <div class="windshield-wiper"></div>
      <div class="dashboard"></div>
      <div class="dashboard-trim"></div>
      <div class="instrument-cluster">
        <span class="dial"></span>
        <span class="dial"></span>
      </div>
      <div class="dash-vents"></div>
      <div class="steering-wheel">
        <span class="wheel-spokes"></span>
        <span class="wheel-hub"></span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.retro-future {
  position: absolute;
  inset: 0;
  overflow: hidden;
  background: #090a1a;
  color: #fff1fb;
}

.retro-future canvas { position: absolute; inset: 0; width: 100%; height: 100%; }

.outside-view,
.cockpit {
  position: absolute;
  inset: 0;
  animation: road-bumps 18s linear infinite paused;
}

.outside-view {
  --overscan: 1.026;
  --bump-x: 3px;
  --bump-y: 5px;
  --bump-roll: .32deg;
  transform: scale(var(--overscan));
}

.cockpit {
  --overscan: 1.009;
  --bump-x: -1px;
  --bump-y: 2px;
  --bump-roll: -.12deg;
  transform: scale(var(--overscan));
}

.is-driving .outside-view,
.is-driving .cockpit { animation-play-state: running; }

@keyframes road-bumps {
  0%, 12%, 16%, 34%, 38%, 62%, 67%, 86%, 90%, 100% {
    transform: scale(var(--overscan));
  }
  13.5%, 63.5% {
    transform: translate(var(--bump-x), calc(-1 * var(--bump-y))) rotate(var(--bump-roll)) scale(var(--overscan));
  }
  14.7%, 65% {
    transform: translate(calc(-.4 * var(--bump-x)), calc(.48 * var(--bump-y))) rotate(calc(-.5 * var(--bump-roll))) scale(var(--overscan));
  }
  35.4%, 87.3% {
    transform: translate(calc(-.7 * var(--bump-x)), calc(-.64 * var(--bump-y))) rotate(calc(-.65 * var(--bump-roll))) scale(var(--overscan));
  }
  36.5%, 88.4% {
    transform: translate(calc(.26 * var(--bump-x)), calc(.28 * var(--bump-y))) rotate(calc(.31 * var(--bump-roll))) scale(var(--overscan));
  }
}

.windshield-glass {
  position: absolute;
  inset: 3% 4% 15%;
  clip-path: polygon(12% 0, 88% 0, 100% 100%, 0 100%);
  background:
    linear-gradient(116deg, transparent 18%, #d1faff0c 22%, #d1faff02 28%, transparent 36%),
    linear-gradient(70deg, transparent 71%, #ffc6f60b 80%, transparent 89%),
    linear-gradient(#172f5266, transparent 22%, transparent 76%, #3620384a);
  pointer-events: none;
}

.road-lyrics { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
.road-lyric {
  position: absolute;
  left: 50%;
  top: 50%;
  width: max-content;
  max-width: 73%;
  margin: 0;
  color: #b8dae4;
  font-size: clamp(23px, 4.5vw, 60px);
  font-weight: 750;
  line-height: 1.24;
  text-align: center;
  text-shadow: 0 2px 5px #141323, 0 0 13px #058ba3;
  transform: translate(-50%, -50%);
  overflow-wrap: anywhere;
  animation: lyric-arrive 360ms cubic-bezier(.2, .65, .3, 1) both;
}

@keyframes lyric-arrive {
  from { opacity: 0; transform: translate(-50%, calc(-50% + 7px)) scale(.98); filter: blur(3px); }
  60% { opacity: .86; filter: blur(.5px); }
  to { opacity: 1; transform: translate(-50%, -50%) scale(1); filter: blur(0); }
}

.lyric-fill {
  position: absolute;
  inset: 0;
  color: #fff2cb;
  text-shadow: 0 2px 4px #240c2c, 0 0 12px #ff56b9, 0 0 25px #fa2187;
  clip-path: inset(-14px calc(100% - var(--lyric-progress)) -14px 0);
  transition: clip-path 80ms linear;
}

.lyric-burst {
  position: absolute;
  inset: 0;
  animation: particle-burst-end 2350ms linear both;
}

.lyric-burst i {
  position: absolute;
  width: var(--particle-size);
  height: var(--particle-size);
  border-radius: 50%;
  background: currentColor;
  box-shadow: 0 0 5px currentColor;
  animation: particle-drift 2240ms linear var(--delay) both;
}

@keyframes particle-burst-end { from, 99% { opacity: 1; } to { opacity: 0; } }

@keyframes particle-drift {
  from { opacity: .96; transform: translate(0, 0) scale(1); }
  24% { opacity: 1; transform: translate(calc(var(--dx) * .26), calc(var(--dy) * .22 + var(--bend))) scale(1); }
  62% { opacity: .70; transform: translate(calc(var(--dx) * .71 + var(--bend)), calc(var(--dy) * .62)) scale(.8); }
  to { opacity: 0; transform: translate(var(--dx), calc(var(--dy) - var(--bend))) scale(.25); }
}

.cockpit { overflow: hidden; pointer-events: none; }
.windshield-header {
  position: absolute;
  inset: 0 0 auto;
  height: 8%;
  background: linear-gradient(#100e19 20%, #251c2e 66%, #15121d 86%, #080810);
  clip-path: polygon(0 0, 100% 0, 100% 100%, 87% 48%, 73% 39%, 27% 39%, 13% 48%, 0 100%);
}

.windshield-pillar {
  position: absolute;
  inset: 0 auto 12% 0;
  width: clamp(46px, 14%, 220px);
  background: #0b0912;
  clip-path: polygon(0 0, 99% 0, 89% 8%, 25% 100%, 0 100%, 55% 8%, 0 4%);
}

.windshield-pillar::after {
  position: absolute;
  inset: 0;
  background: linear-gradient(106deg, #14101b 22%, #433247 60%, #342738 82%, #15111c);
  clip-path: polygon(68% 0, 93% 0, 83% 9%, 20% 100%, 5% 100%, 61% 8%);
  content: '';
}

.pillar-right { inset: 0 0 10% auto; transform: scaleX(-1); }
.windshield-seal {
  position: absolute;
  inset: auto -2% 15%;
  height: 6%;
  border-top: 2px solid #75657e70;
  border-radius: 48% 48% 0 0 / 68% 68% 0 0;
  background: linear-gradient(#15131f, #0c0a13);
}

.windshield-wiper {
  position: absolute;
  left: 51%;
  bottom: 18%;
  width: 29%;
  height: 3px;
  border-radius: 2px;
  background: #10121a;
  box-shadow: 0 -1px #5f52615e;
  transform: rotate(5deg);
  transform-origin: right;
}

.rearview-mirror {
  position: absolute;
  top: 3.7%;
  left: 50%;
  width: clamp(58px, 13%, 154px);
  height: clamp(12px, 3vh, 29px);
  transform: translateX(-50%);
  border: 3px solid #171322;
  border-radius: 5px 5px 9px 9px;
  background: linear-gradient(#12364b, #2c4e65 59%, #5c375a 60%, #261b37 100%);
  box-shadow: 0 4px 9px #07071399;
}

.rearview-mirror::before {
  position: absolute;
  left: 45%;
  bottom: 100%;
  width: 10%;
  height: 1.6vh;
  background: linear-gradient(90deg, #0c0a13, #33273b, #151019);
  content: '';
}

.dashboard {
  position: absolute;
  inset: auto -3% 0;
  height: 20%;
  clip-path: polygon(0 26%, 9% 18%, 21% 13%, 25% 5%, 42% 5%, 49% 13%, 69% 18%, 88% 17%, 100% 25%, 100% 100%, 0 100%);
  background:
    radial-gradient(ellipse at 77% 0%, #6b316372, transparent 60%),
    repeating-linear-gradient(112deg, #ffffff02 0 1px, transparent 1px 4px),
    linear-gradient(180deg, #4f3a55 0%, #251d2d 21%, #12101a 41%, #090910 100%);
}

.dashboard-trim {
  position: absolute;
  right: 4%;
  bottom: 6%;
  width: 45%;
  height: 9%;
  border-top: 1px solid #a5709366;
  border-radius: 50% 18% 0 0 / 22% 14% 0 0;
  box-shadow: 0 -1px #08080db3;
}

.instrument-cluster {
  position: absolute;
  left: 33%;
  bottom: 0;
  display: flex;
  gap: 8%;
  justify-content: center;
  width: clamp(94px, 19%, 264px);
  height: 16%;
  padding-top: 1.2vh;
  border: 1px solid #3b2945;
  border-radius: 42% 42% 5% 5% / 38% 38% 5% 5%;
  background: linear-gradient(#1e152a, #080812);
  transform: translateX(-50%);
}

.dial {
  position: relative;
  width: 34%;
  height: 70%;
  max-height: 64px;
  border: 1px solid #586d8a;
  border-bottom-color: #261a33;
  border-radius: 50%;
  background:
    radial-gradient(ellipse, #132136 0 58%, transparent 61%),
    repeating-conic-gradient(from -128deg, #8ac8ce8f 0deg 2deg, #111727 2deg 16deg);
  box-shadow: inset 0 2px 6px #16728740, 0 0 6px #00cdff35;
}

.dial::after {
  position: absolute;
  top: 49%;
  left: 50%;
  width: 36%;
  height: 1px;
  background: #ff78b0;
  box-shadow: 0 0 4px #ff2b89;
  transform: rotate(-48deg);
  transform-origin: left center;
  content: '';
}

.dash-vents {
  position: absolute;
  right: 18%;
  bottom: 8%;
  width: 20%;
  height: 4%;
  border: 3px solid #151221;
  border-radius: 4px;
  background: repeating-linear-gradient(#090911 0 4px, #36273c 4px 5px);
}

.steering-wheel {
  position: absolute;
  left: 33%;
  bottom: 0;
  width: clamp(117px, min(30vw, 42vh), 304px);
  aspect-ratio: 1.14;
  box-sizing: border-box;
  transform: translate(-50%, 41%);
  border: clamp(10px, 1.6vw, 22px) solid #14101e;
  border-top-color: #33263e;
  border-radius: 50%;
  box-shadow: 0 -2px 0 #58415c, 0 1px 9px #030308aa, inset 0 2px 0 #514358, inset 0 5px 0 #100d18;
}

.wheel-spokes {
  position: absolute;
  inset: 37% -4% 0;
  background: linear-gradient(#2f2639, #090911);
  clip-path: polygon(0 10%, 40% 28%, 60% 28%, 100% 10%, 100% 29%, 62% 45%, 55% 100%, 45% 100%, 38% 45%, 0 29%);
}

.wheel-hub {
  position: absolute;
  top: 49%;
  left: 50%;
  width: 28%;
  height: 23%;
  border: 1px solid #403646;
  border-radius: 22% 22% 42% 42%;
  background: linear-gradient(#27202e, #121018);
  transform: translateX(-50%);
}

@media (prefers-reduced-motion: reduce) {
  .outside-view, .cockpit, .road-lyric { animation: none; }
  .lyric-fill { transition: none; }
  .lyric-burst { display: none; }
}
</style>
