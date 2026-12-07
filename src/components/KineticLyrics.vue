<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue';

interface Line { time: number; text: string }
interface Group { start: number; lines: Line[] }
interface Pose { x: number; y: number; angle: number }
const props = defineProps<{
  lines: Line[]; active: number;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const elements = new Map<number, HTMLElement>();
const sizes = ref<{ width: number; height: number }[]>([]);
const groups = ref<Group[]>([]);
const displayedGroup = ref(0);
const revealedGroup = ref(0);
let timer: number | undefined;
let observer: ResizeObserver | undefined;
const rotations = new Set<Animation>();

function cancelRotations(): void {
  rotations.forEach(animation => animation.cancel());
  rotations.clear();
}

watch(() => props.lines, (lines) => {
  window.clearTimeout(timer);
  timer = undefined;
  const result: Group[] = [];
  for (let start = 0; start < lines.length;) {
    const remaining = lines.length - start;
    const choices = [3, 3, 3, 4, 5, 6].filter(size => remaining === size || remaining - size >= 3);
    const count = choices.length ? choices[Math.floor(Math.random() * choices.length)] : remaining;
    result.push({ start, lines: lines.slice(start, start + count) });
    start += count;
  }
  groups.value = result;
  void nextTick(measure);
}, { immediate: true });

const currentGroup = computed(() => Math.max(0, groups.value.findIndex(group =>
  props.active < group.start + group.lines.length)));

function measure(): void {
  sizes.value = groups.value.map((_, index) => {
    const element = elements.get(index);
    return { width: element?.offsetWidth ?? 0, height: element?.offsetHeight ?? 0 };
  });
}

function bind(element: unknown, index: number): void {
  if (!(element instanceof HTMLElement)) {
    const previous = elements.get(index);
    if (previous) observer?.unobserve(previous);
    elements.delete(index);
    return;
  }
  if (!observer) observer = new ResizeObserver(measure);
  elements.set(index, element);
  observer.observe(element);
}

function turnGeometry(index: number, previous: Pose, size: { width: number; height: number }) {
  const direction = index === 1 ? -1 : 1;
  // The third block turns the accumulated scene around its top-left corner.
  const topLeft = index === 3;
  return {
    direction,
    pivot: {
      x: previous.x + (direction === 1 && !topLeft ? size.width : 0),
      y: previous.y + (topLeft ? 0 : size.height),
    },
    nextX: topLeft ? previous.x + 12
      : direction === 1 ? previous.x + size.width + size.height + 12 : previous.x + 12,
    nextY: topLeft ? previous.y + size.width : previous.y + size.height,
  };
}

// Continue accumulating turns after the introductory counterclockwise turn.
const layouts = computed(() => {
  const stages: Pose[][] = [];
  let poses: Pose[] = [];
  for (let index = 0; index < groups.value.length; index++) {
    if (index === 0) {
      poses = [{ x: 0, y: 0, angle: 0 }];
    } else {
      const previous = poses[index - 1];
      const size = sizes.value[index - 1] ?? { width: 0, height: 0 };
      const { direction, pivot, nextX, nextY } = turnGeometry(index, previous, size);
      const nextSize = sizes.value[index] ?? { width: 0, height: 0 };
      poses = poses.map(pose => ({
        x: pivot.x - direction * (pose.y - pivot.y),
        y: pivot.y + direction * (pose.x - pivot.x),
        angle: pose.angle + direction * 90,
      }));
      let x = nextX;
      const y = nextY;
      const boxes = poses.map((pose, oldIndex) => {
        const oldSize = sizes.value[oldIndex] ?? { width: 0, height: 0 };
        const angle = pose.angle * Math.PI / 180;
        const dx = oldSize.width * Math.cos(angle);
        const dy = oldSize.width * Math.sin(angle);
        const hx = -oldSize.height * Math.sin(angle);
        const hy = oldSize.height * Math.cos(angle);
        return {
          left: pose.x + Math.min(0, dx) + Math.min(0, hx),
          right: pose.x + Math.max(0, dx) + Math.max(0, hx),
          top: pose.y + Math.min(0, dy) + Math.min(0, hy),
          bottom: pose.y + Math.max(0, dy) + Math.max(0, hy),
        };
      }).sort((a, b) => a.left - b.left);
      for (const box of boxes) {
        if (box.top < y + nextSize.height && box.bottom > y &&
            box.left < x + nextSize.width + 12 && box.right + 12 > x) {
          x = box.right + 12;
        }
      }
      poses.push({ x, y, angle: 0 });
    }
    stages.push(poses);
  }
  return stages;
});

watch(displayedGroup, (current, previous) => {
  cancelRotations();
  if (current !== previous + 1 || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const oldPoses = layouts.value[previous];
  const lastGroup = oldPoses?.[previous];
  const size = sizes.value[previous];
  if (!lastGroup || !size) return;

  const { direction, pivot } = turnGeometry(current, lastGroup, size);

  oldPoses.forEach((pose, index) => {
    const element = elements.get(index);
    if (!element) return;
    const frames = Array.from({ length: 61 }, (_, frame) => {
      const degrees = direction * 90 * frame / 60;
      const radians = degrees * Math.PI / 180;
      const dx = pose.x - pivot.x;
      const dy = pose.y - pivot.y;
      const x = pivot.x + dx * Math.cos(radians) - dy * Math.sin(radians);
      const y = pivot.y + dx * Math.sin(radians) + dy * Math.cos(radians);
      return { transform: `translate(${x}px, ${y}px) rotate(${pose.angle + degrees}deg)` };
    });
    const animation = element.animate(frames, { duration: 820, easing: 'ease-out' });
    rotations.add(animation);
    animation.onfinish = () => rotations.delete(animation);
  });
}, { flush: 'post' });

watch(currentGroup, (current, previous) => {
  cancelRotations();
  window.clearTimeout(timer);
  timer = undefined;
  if (previous !== undefined && current === previous + 1) {
    timer = window.setTimeout(() => {
      displayedGroup.value = current;
      timer = window.setTimeout(() => {
        revealedGroup.value = current;
        timer = undefined;
      }, 820);
    }, 600);
  } else {
    displayedGroup.value = current;
    revealedGroup.value = current;
  }
}, { immediate: true });

const camera = computed(() => {
  const index = revealedGroup.value;
  const pose = layouts.value[index]?.[index];
  const size = sizes.value[index];
  return { x: (pose?.x ?? 0) + (size?.width ?? 0) / 2, y: (pose?.y ?? 0) + (size?.height ?? 0) / 2 };
});

function position(index: number): Record<string, string> {
  const pose = layouts.value[displayedGroup.value]?.[index] ?? { x: 0, y: 0, angle: 0 };
  return { transform: `translate(${pose.x}px, ${pose.y}px) rotate(${pose.angle}deg)`,
    visibility: index <= revealedGroup.value ? 'visible' : 'hidden' };
}

onBeforeUnmount(() => { window.clearTimeout(timer); observer?.disconnect(); cancelRotations(); });
</script>

<template>
  <div ref="stage" class="kinetic-stage">
    <div class="camera" :style="{ transform: `translate(${-camera.x}px, ${-camera.y}px)` }">
      <div
        v-for="(group, index) in groups"
        :key="group.start"
        :ref="element => bind(element, index)"
        class="lyric-group"
        :style="position(index)"
      >
        <div
          v-for="(line, row) in group.lines"
          :key="row"
          role="button"
          class="lyric-line"
          :class="{ shown: group.start + row <= active, current: group.start + row === active }"
          :style="{ '--lyric-size': [30, 18, 24, 21, 19, 23][row] + 'px', '--lyric-row': row }"
          :aria-disabled="group.start + row > active"
          :tabindex="group.start + row <= active ? 0 : undefined"
          @click="group.start + row <= active && emit('seek', line.time)"
          @keydown.enter.prevent="group.start + row <= active && emit('seek', line.time)"
        ><span class="line-impact" :class="{ 'lyric-glow-line': group.start + row === active }"><span
          v-for="(character, glyph) in Array.from(line.text || '♪')" :key="glyph"
          class="kinetic-glyph" :style="{ '--glyph-delay': Math.min(glyph * 22, 360) + 'ms', '--glyph-tilt': (glyph % 2 ? 7 : -7) + 'deg' }"
        ><span :class="{ 'lyric-glow-glyph': group.start + row === active }"
          :style="{ '--lyric-glow-delay': Math.min(glyph * 55, 2400) + 'ms' }">{{ character === ' ' ? '\u00a0' : character }}</span></span></span></div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.lyric-line {
  font-size: var(--lyric-size);
  transition-delay: calc(var(--lyric-row, 0) * 70ms);
}
@media (min-width: 1024px) {
  .lyric-line { font-size: calc(var(--lyric-size) * 1.6); }
}
.kinetic-stage { position: relative; width: 100%; height: 100%; overflow: hidden; container-type: size; }
.camera { position: absolute; left: 50%; top: 50%; transition: transform 820ms ease-out; }
.lyric-group { position: absolute; width: max-content; max-width: 80cqw; transform-origin: 0 0; display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
.lyric-line { display: block; width: fit-content; max-width: 100%; padding: 0; border: 0; text-align: left; line-height: 1.22; background: transparent; color: var(--color-ink, #eee); overflow-wrap: anywhere; cursor: pointer; opacity: 0; transform: translateY(30px) scale(.965); filter: blur(3px); transition: opacity 640ms cubic-bezier(.22, 1, .36, 1), transform 640ms cubic-bezier(.22, 1, .36, 1), filter 640ms cubic-bezier(.22, 1, .36, 1); }
.lyric-line:nth-child(3n + 2) { transform: translateX(-40px); }
.lyric-line:nth-child(3n) { transform: scale(.6); transform-origin: left center; }
.lyric-line.shown { opacity: 1; transform: none; filter: none; }
.lyric-line.current { color: #ff4d5e; }
.lyric-group .lyric-line.current {
  font-weight: 700;
  letter-spacing: .01em;
  transform: scale(1.34);
  transform-origin: left center;
}
.line-impact { display: inline-block; transform-origin: left center; }
.kinetic-glyph { display: inline-block; white-space: pre; }
.lyric-line.shown:not(.current) { opacity: .42; }
.lyric-line.current .line-impact { animation: line-impact 650ms cubic-bezier(.16, 1, .3, 1) both; }
.lyric-line.current .kinetic-glyph {
  animation: glyph-impact 580ms cubic-bezier(.16, 1, .3, 1) both;
  animation-delay: var(--glyph-delay);
}
@keyframes line-impact {
  0% { transform: translateX(-18px) scaleX(1.12) scaleY(.9); }
  38% { transform: translateX(4px) scaleX(.98) scaleY(1.04); }
  68% { transform: translateX(-1px) scale(1.015); }
  100% { transform: none; }
}
@keyframes glyph-impact {
  0% { opacity: 0; transform: translateY(35%) scale(1.65) rotate(var(--glyph-tilt)); filter: blur(5px); }
  52% { opacity: 1; transform: translateY(-5%) scale(.95) rotate(0deg); filter: blur(0); }
  76% { transform: translateY(1%) scale(1.035); }
  100% { opacity: 1; transform: none; filter: none; }
}
@media (prefers-reduced-motion: reduce) {
  .camera, .lyric-group, .lyric-line { transition: none; }
  .lyric-line.current .line-impact, .lyric-line.current .kinetic-glyph { animation: none; }
}
</style>
