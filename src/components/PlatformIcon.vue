<script setup lang="ts">
defineProps<{ platform: string; mark: string }>();

const icons: Record<string, string> = { netease: 'wyy.png', qq: 'qq.png', kugou: 'kg.png', qishui: 'qishui.png' };
const base = import.meta.env.BASE_URL;
</script>

<template>
  <span class="grid shrink-0 place-items-center overflow-hidden" aria-hidden="true">
    <img v-if="icons[platform]" :src="base + icons[platform]" alt="" class="block h-full w-full object-contain" />
    <template v-else>{{ mark }}</template>
  </span>
</template>
