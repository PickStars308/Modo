<script setup lang="ts">
import GlowLyricText from './GlowLyricText.vue';
const props = defineProps<{
  lines: { time: number; text: string }[];
  active: number;
  cover: string;
  title: string;
  artist: string;
}>();
const emit = defineEmits<{ seek: [time: number] }>();

function gearOutline(radius: number, teeth: number, depth: number): string {
  return Array.from({ length: teeth * 4 }, (_, index) => {
    const position = index % 4;
    const angle = ((Math.floor(index / 4) + [.05, .25, .69, .89][position]) / teeth) * Math.PI * 2;
    const edge = position === 1 || position === 2 ? radius : radius - depth;
    return `${(Math.cos(angle) * edge).toFixed(2)},${(Math.sin(angle) * edge).toFixed(2)}`;
  }).join(' ');
}

const crown = gearOutline(228, 54, 5.5);
const gears = [
  { x: 48, y: -102, radius: 56, teeth: 22, angle: 15 },
  { x: 112, y: -48, radius: 33, teeth: 15, angle: -6 },
  { x: 88, y: 104, radius: 66, teeth: 26, angle: 8 },
  { x: 157, y: 48, radius: 30, teeth: 14, angle: 18 },
].map(gear => ({ ...gear, outline: gearOutline(gear.radius, gear.teeth, gear.radius * .08) }));
const ticks = Array.from({ length: 60 }, (_, index) => ({
  angle: index * 6, start: index % 5 === 0 ? 193 : 209,
}));

function lineStyle(index: number) {
  const offset = index - props.active;
  const distance = Math.abs(offset);
  return {
    transform: `translateY(-50%) rotate(${offset * 15}deg) translateX(var(--lyric-inset))`,
    opacity: distance <= 4 ? (distance === 0 ? 1 : .63 - distance * .12) : 0,
    pointerEvents: distance <= 4 ? undefined : 'none' as const,
    zIndex: 5 - Math.min(distance, 4),
  };
}
</script>

<template>
  <div class="clock-layout">
    <div class="clock-lyrics">
      <svg class="clock-dial" viewBox="-250 -250 500 500" fill="none" aria-hidden="true">
        <g class="clock-rings">
          <circle v-for="radius in [39, 83, 144, 179, 188, 224, 242]" :key="radius" :r="radius" />
          <line v-for="tick in ticks" :key="tick.angle" :x1="tick.start" x2="218" :transform="`rotate(${tick.angle})`" />
        </g>
        <g class="clock-bridges">
          <path d="M-5-32 38-157Q51-169 66-163L80-154M30 18 167 74Q183 80 176 93L168 107M12 26 42 151Q47 163 64 164L91 164" />
          <path d="M19-55 25-74M27-83 33-101M125 59 145 68M20 62 28 92" />
          <circle v-for="point in [[60, -157], [173, 88], [52, 155], [143, -112], [44, 183]]" :key="point[0]"
            :cx="point[0]" :cy="point[1]" r="3" />
        </g>
        <g class="clock-gears">
          <polygon :points="crown" class="clock-crown" />
          <g v-for="gear in gears" :key="gear.x" :transform="`translate(${gear.x} ${gear.y}) rotate(${gear.angle})`">
            <polygon :points="gear.outline" />
            <circle :r="gear.radius * .79" />
            <circle :r="gear.radius * .19" />
            <g v-for="angle in [0, 90, 180, 270]" :key="angle" :transform="`rotate(${angle})`">
              <line :x1="gear.radius * .2" :x2="gear.radius * .39" />
              <circle :cx="gear.radius * .53" :r="gear.radius * .14" />
            </g>
          </g>
          <circle r="6" class="clock-pivot" />
        </g>
      </svg>
      <span class="clock-hand" aria-hidden="true"></span>
      <button v-for="(line, index) in lines" :key="index" type="button" class="clock-line"
        :class="{ 'clock-line-current': index === active }" :style="lineStyle(index)"
        :tabindex="index === active ? 0 : -1" :aria-hidden="Math.abs(index - active) > 4"
        @click="emit('seek', line.time)" @keydown.enter.prevent="emit('seek', line.time)">
        <GlowLyricText v-if="index === active" :key="index" :text="line.text || '♪'" />
        <template v-else>{{ line.text || '♪' }}</template>
      </button>
    </div>

    <div class="clock-album">
      <div class="clock-cover">
        <img v-if="cover" :src="cover" alt="" class="block h-full w-full object-cover" />
      </div>
      <p class="clock-title">{{ title }}</p>
      <p class="clock-artist">{{ artist }}</p>
    </div>
  </div>
</template>

<style scoped>
.clock-layout {
  --dial-size: min(92vh, 64vw);
  --lyric-inset: calc(var(--dial-size) * .505 + clamp(8px, 1vw, 26px));
  position: relative;
  display: grid;
  grid-template-columns: minmax(0, 1fr) min(21vw, 41vh);
  align-items: center;
  gap: clamp(12px, 3vw, 68px);
  box-sizing: border-box;
  width: 100%;
  height: 100%;
  padding-inline-end: 6%;
}
.clock-lyrics {
  position: relative;
  min-width: 0;
  height: 100%;
}
.clock-dial {
  position: absolute;
  top: 50%;
  left: 0;
  width: var(--dial-size);
  height: var(--dial-size);
  overflow: visible;
  translate: -50% -50%;
  pointer-events: none;
}
.clock-rings { stroke: #f3f3f3; stroke-width: .7; opacity: .34; }
.clock-bridges { stroke: #ededed; stroke-width: .85; opacity: .29; }
.clock-gears { stroke: #ededed; stroke-width: 1; opacity: .55; stroke-linejoin: round; }
.clock-crown { stroke-width: 1.25; }
.clock-pivot { fill: #ededed; }
.clock-hand {
  position: absolute;
  z-index: 4;
  top: 50%;
  left: 0;
  width: calc(var(--lyric-inset) - 7px);
  height: 1px;
  translate: 0 -50%;
  background: #ffffffb0;
  pointer-events: none;
}
.clock-hand::after {
  position: absolute;
  top: 50%;
  right: 1px;
  width: 5px;
  height: 5px;
  border-top: 1px solid #ffffffd0;
  border-right: 1px solid #ffffffd0;
  transform: translateY(-50%) rotate(45deg);
  content: '';
}
.clock-line {
  position: absolute;
  top: 50%;
  left: 0;
  max-width: calc(100% - var(--lyric-inset));
  padding: 0;
  overflow: hidden;
  border: 0;
  background: transparent;
  color: #f1f1f1;
  font-size: clamp(11px, min(1.7vw, 3.1vh), 46px);
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
  transform-origin: left center;
  transition: transform 500ms ease-out, opacity 500ms ease-out, color 300ms ease;
  cursor: pointer;
}
.clock-line-current { color: #fff; font-size: clamp(14px, min(2.5vw, 5vh), 75px); font-weight: 650; }
.clock-album { min-width: 0; }
.clock-cover {
  box-sizing: border-box;
  width: 100%;
  aspect-ratio: 1;
  overflow: hidden;
  border: 1px solid #ffffff20;
  border-radius: clamp(8px, 1.5vw, 19px);
  background: #ffffff0f;
  box-shadow: 0 12px 26px #0005;
}
.clock-title, .clock-artist { margin: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.clock-title { margin-top: clamp(5px, 1.2vw, 14px); color: #fff; font-size: clamp(11px, min(1.85vw, 3.7vh), 50px); font-weight: 650; }
.clock-artist { margin-top: 3px; color: #ffffffc0; font-size: clamp(9px, min(1.3vw, 2.6vh), 34px); }

@media (max-aspect-ratio: 1/1) {
  .clock-layout {
    --dial-size: 53vw;
    grid-template-columns: minmax(0, 1fr) 23vw;
  }
}

@media (prefers-reduced-motion: reduce) {
  .clock-line { transition: none; }
}
</style>
