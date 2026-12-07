<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from '../lib/liquidGlassSurface';

withDefaults(defineProps<{ as?: 'div' | 'form' | 'button' }>(), { as: 'div' });
</script>

<template>
  <component :is="as" v-liquid-glass><slot /></component>
</template>
