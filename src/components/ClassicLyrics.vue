<script setup lang="ts">
import { nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

/** Classic stacked lyrics: one line per row, the active line enlarged and centred. */
const props = defineProps<{
  lines: { time: number; text: string }[];
  active: number;
}>();
const emit = defineEmits<{ seek: [time: number] }>();

const stage = ref<HTMLElement | null>(null);
const rows = ref<HTMLElement[]>([]);
const offset = ref(0);

/** Centres the active row inside the stage. */
function recentre(): void {
  const container = stage.value;
  const row = rows.value[props.active];
  if (!container || !row) return;
  offset.value = row.offsetTop + row.offsetHeight / 2 - container.clientHeight / 2;
}

watch(() => props.active, async () => {
  await nextTick();
  recentre();
});

watch(() => props.lines, async () => {
  await nextTick();
  recentre();
});

let observer: ResizeObserver | undefined;
onMounted(() => {
  recentre();
  if (stage.value) {
    observer = new ResizeObserver(() => recentre());
    observer.observe(stage.value);
  }
});
onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
  <div ref="stage" class="classic-lyrics">
    <div class="classic-track" :style="{ transform: `translate3d(0, ${-offset}px, 0)` }">
      <button v-for="(line, index) in lines" :key="index" :ref="el => { if (el) rows[index] = el as HTMLElement }"
        type="button" class="classic-line"
        :class="{ 'is-active': index === active, 'is-near': Math.abs(index - active) === 1 }"
        :aria-current="index === active ? 'true' : undefined" @click="emit('seek', line.time)">
        {{ line.text || '♪' }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.classic-lyrics {
  position: absolute;
  inset: 0;
  overflow: hidden;
  mask-image: linear-gradient(to bottom, transparent, #000 18%, #000 82%, transparent);
}

.classic-track {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: clamp(12px, 1.9vh, 26px);
  padding-block: 38vh;
  transition: transform 420ms cubic-bezier(.22, 1, .36, 1);
}

@media (prefers-reduced-motion: reduce) {
  .classic-track { transition: none; }
}

.classic-line {
  max-width: min(78vw, 780px);
  padding: 0;
  border: 0;
  background: none;
  color: rgb(255 255 255 / 38%);
  font: inherit;
  font-size: clamp(15px, 2.1vh, 24px);
  line-height: 1.5;
  text-align: center;
  cursor: pointer;
  transition: color 200ms ease, font-size 200ms ease, opacity 200ms ease;
}

.classic-line.is-near {
  color: rgb(255 255 255 / 62%);
}

.classic-line.is-active {
  color: #fff;
  font-size: clamp(21px, 3.1vh, 36px);
  font-weight: 600;
  text-shadow: 0 2px 26px rgb(0 0 0 / 45%);
}

.classic-line:focus-visible {
  outline: 2px solid rgb(255 255 255 / 55%);
  outline-offset: 4px;
}
</style>
