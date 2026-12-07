<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue';
import type { Track } from '../lib/api';

const props = defineProps<{ tracks: Track[]; currentKey?: string; identify: (track: Track) => string }>();
const emit = defineEmits<{ select: [track: Track] }>();

const root = ref<HTMLElement>();

const match = (track: Track): boolean => {
  const key = props.currentKey;
  if (!key) return false;
  return props.identify(track) === key;
};

async function locate(): Promise<void> {
  if (!props.currentKey) return;
  await nextTick();
  const el = root.value?.querySelector<HTMLElement>('[aria-current="true"]');
  if (!el) return;
  el.scrollIntoView({ block: 'center', behavior: 'smooth' });
}

onMounted(locate);
watch(() => props.currentKey, locate);
watch(() => props.tracks.length, locate);
</script>

<template>
  <div ref="root" class="flex flex-col gap-1">
    <button v-for="track in tracks" :key="identify(track)" type="button"
      class="flex w-full items-center gap-3 rounded-lg border-0 bg-transparent p-2 text-left text-ink hover:bg-white/8"
      :aria-current="match(track) ? 'true' : undefined"
      @click="emit('select', track)">
      <span class="min-w-0 flex-1">
        <span class="block truncate text-sm">{{ track.name }}</span>
        <span class="block truncate text-[11px] text-ink-dim">{{ track.artist }}</span>
      </span>
      <svg v-if="match(track)" class="h-4 w-4 shrink-0 fill-current text-[var(--accent)]" viewBox="0 0 24 24" aria-hidden="true">
        <path d="M5 9h3v6H5zm5-4h3v14h-3zm5 2h3v10h-3z" />
      </svg>
    </button>
  </div>
</template>
