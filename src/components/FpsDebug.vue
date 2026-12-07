<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from 'vue';
const fps = ref<number>();
let frame = 0, start = 0, frames = 0;
function sample(now: number): void {
  frame = requestAnimationFrame(sample);
  if (document.hidden) { start = 0; frames = 0; return; }
  if (!start) { start = now; frames = 0; return; }
  frames++;
  if (now - start >= 700) { fps.value = Math.round(frames * 1000 / (now - start)); start = now; frames = 0; }
}
onMounted(() => { frame = requestAnimationFrame(sample); });
onBeforeUnmount(() => cancelAnimationFrame(frame));
</script>
<template>
  <Teleport to="body"><div class="pointer-events-none fixed left-3 top-12 z-[9999] rounded-md border border-white/15 bg-black/75 px-2 py-1 font-mono text-[11px] tabular-nums text-emerald-300" aria-label="页面帧率">{{ fps ?? '—' }} FPS</div></Teleport>
</template>