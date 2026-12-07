<script setup lang="ts">
import { startResize, type ResizeDirection } from '../lib/window';

const base = 'pointer-events-auto absolute';

const handles: Array<{ direction: ResizeDirection; className: string }> = [
  { direction: 'North', className: `${base} left-2 right-2 top-0 h-[5px] cursor-ns-resize` },
  { direction: 'South', className: `${base} bottom-0 left-2 right-2 h-[5px] cursor-ns-resize` },
  { direction: 'West', className: `${base} bottom-2 left-0 top-2 w-[5px] cursor-ew-resize` },
  { direction: 'East', className: `${base} bottom-2 right-0 top-2 w-[5px] cursor-ew-resize` },
  { direction: 'NorthWest', className: `${base} left-0 top-0 h-2.5 w-2.5 cursor-nwse-resize` },
  { direction: 'NorthEast', className: `${base} right-0 top-0 h-2.5 w-2.5 cursor-nesw-resize` },
  { direction: 'SouthWest', className: `${base} bottom-0 left-0 h-2.5 w-2.5 cursor-nesw-resize` },
  { direction: 'SouthEast', className: `${base} bottom-0 right-0 h-2.5 w-2.5 cursor-nwse-resize` },
];
</script>

<template>

  <div class="pointer-events-none absolute inset-0 z-50" aria-hidden="true">
    <div v-for="handle in handles" :key="handle.direction" :class="handle.className"
      @pointerdown.prevent="startResize(handle.direction)"></div>
  </div>
</template>
