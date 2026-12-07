<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from 'vue';
import { createRailNightRenderer } from '../lib/railNight';

const props = defineProps<{ preview?: boolean }>();
const canvas = ref<HTMLCanvasElement | null>(null);
let dispose: (() => void) | undefined;

onMounted(() => {
  const element = canvas.value!;
  const brush = element.getContext('2d');
  if (!brush) return;
  const render = createRailNightRenderer();
  const motion = matchMedia('(prefers-reduced-motion: reduce)');
  let frame = 0;
  let elapsed = 0;
  let last = 0;
  function tick(now: number) {
    if (!last) last = now;
    elapsed += Math.min(now-last,100)/1000;
    last = now;
    render(brush!, elapsed);
    frame = requestAnimationFrame(tick);
  }
  function refresh() {
    cancelAnimationFrame(frame);
    last = 0;
    const ratio=Math.min(devicePixelRatio || 1, 2);
    element.width=Math.max(1,Math.round(element.clientWidth*ratio));
    element.height=Math.max(1,Math.round(element.clientHeight*ratio));
    render(brush!, elapsed, !props.preview && !motion.matches);
    if (!props.preview && !motion.matches && !document.hidden) frame=requestAnimationFrame(tick);
  }
  const observer=new ResizeObserver(refresh);
  observer.observe(element);
  motion.addEventListener('change',refresh);
  document.addEventListener('visibilitychange',refresh);
  refresh();
  dispose=() => {
    observer.disconnect();
    motion.removeEventListener('change',refresh);
    document.removeEventListener('visibilitychange',refresh);
    cancelAnimationFrame(frame);
  };
});
onBeforeUnmount(() => dispose?.());
</script>

<template><canvas ref="canvas" aria-hidden="true" /></template>
