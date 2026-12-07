<script setup lang="ts">
defineProps<{ text: string; sizes?: number[] }>();
</script>

<template>
  <span class="lyric-glow-line"><span v-for="(glyph, index) in Array.from(text)" :key="index"
    class="lyric-glow-glyph" :style="{
      '--lyric-glow-delay': Math.min(index * 55, 2400) + 'ms',
      fontSize: sizes?.[index] ? sizes[index] + 'em' : undefined,
    }">{{ glyph }}</span></span>
</template>
