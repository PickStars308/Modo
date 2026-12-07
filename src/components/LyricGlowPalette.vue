<script setup lang="ts">
import { computed, ref, watch } from 'vue';

const props = defineProps<{ color: string }>();
const emit = defineEmits<{ change: [color: string] }>();
const swatches = ['#b9d2ff', '#65dfff', '#83edb4', '#ffe493', '#ff9055', '#ff82a8', '#c8a5ff', '#ffffff'];
const hue = ref(0);
const saturation = ref(0);
const brightness = ref(1);
const hex = ref('');
const clamp = (value: number) => Math.max(0, Math.min(1, value));

const selectedColor = computed(() => {
  const peak = brightness.value;
  const chroma = peak * saturation.value;
  const channel = (offset: number) => {
    const phase = (offset + hue.value / 60) % 6;
    const value = peak - chroma * Math.max(0, Math.min(phase, 4 - phase, 1));
    return Math.round(value * 255).toString(16).padStart(2, '0');
  };
  return '#' + channel(5) + channel(3) + channel(1);
});

watch(() => props.color, color => {
  const normalized = color.toLowerCase();
  hex.value = normalized;
  if (normalized === selectedColor.value) return;
  const [red, green, blue] = [1, 3, 5].map(index => parseInt(normalized.slice(index, index + 2), 16) / 255);
  const highest = Math.max(red, green, blue);
  const delta = highest - Math.min(red, green, blue);
  brightness.value = highest;
  saturation.value = highest === 0 ? 0 : delta / highest;
  if (delta > 0) {
    const sector = highest === red ? (green - blue) / delta
      : highest === green ? (blue - red) / delta + 2 : (red - green) / delta + 4;
    hue.value = (sector * 60 + 360) % 360;
  }
}, { immediate: true });

function publish(): void {
  hex.value = selectedColor.value;
  if (hex.value !== props.color) emit('change', hex.value);
}

function updatePlane(event: PointerEvent): void {
  const plane = event.currentTarget as HTMLElement;
  if (event.type === 'pointerdown') {
    if (event.button !== 0) return;
    plane.focus();
    plane.setPointerCapture(event.pointerId);
  } else if (!plane.hasPointerCapture(event.pointerId)) return;
  const bounds = plane.getBoundingClientRect();
  saturation.value = clamp((event.clientX - bounds.left) / bounds.width);
  brightness.value = clamp(1 - (event.clientY - bounds.top) / bounds.height);
  publish();
}

function onPlaneKey(event: KeyboardEvent): void {
  const increments: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowDown: [0, -1], ArrowUp: [0, 1] };
  const increment = increments[event.key];
  if (!increment) return;
  event.preventDefault();
  const step = event.shiftKey ? .1 : .02;
  saturation.value = clamp(saturation.value + increment[0] * step);
  brightness.value = clamp(brightness.value + increment[1] * step);
  publish();
}

function updateHex(value: string): void {
  hex.value = value;
  const digits = value.trim().replace(/^#/, '');
  if (/^[\da-f]{6}$/i.test(digits)) emit('change', '#' + digits.toLowerCase());
}
</script>

<template>
  <section class="palette" aria-label="外发光调色板">
    <h3>外发光调色板</h3>
    <div class="color-plane" tabindex="0" role="group" aria-label="饱和度和明度，使用方向键调整"
      :style="{ '--base-hue': `hsl(${hue} 100% 50%)` }"
      @pointerdown="updatePlane" @pointermove="updatePlane" @keydown="onPlaneKey">
      <span class="cursor" aria-hidden="true"
        :style="{ left: saturation * 100 + '%', top: (1 - brightness) * 100 + '%', backgroundColor: selectedColor }" />
    </div>
    <input :value="hue" class="hue-strip" type="range" min="0" max="359" step="1"
      aria-label="色相" @input="hue = Number(($event.target as HTMLInputElement).value); publish()" />
    <div class="swatches">
      <button v-for="swatch in swatches" :key="swatch" type="button" :aria-label="swatch"
        :aria-pressed="color.toLowerCase() === swatch" :style="{ backgroundColor: swatch }" @click="updateHex(swatch)" />
    </div>
    <label class="hex-label">
      <span class="sample" :style="{ backgroundColor: selectedColor }" aria-hidden="true"></span>
      <span class="sr-only">HEX 色值</span>
      <input class="hex-input" type="text" maxlength="7" spellcheck="false" autocomplete="off"
        :value="hex" @input="updateHex(($event.target as HTMLInputElement).value)" @blur="hex = color" />
    </label>
  </section>
</template>

<style scoped>
.palette {
  min-width: 0; min-height: 0; overflow: auto; align-content: start; display: grid; gap: 10px;
  padding: 10px; border: 1px solid #ffffff1a; border-radius: 12px; background: #ffffff0d;
}
h3 { margin: 0; font-size: 11px; font-weight: 500; color: var(--ink-faint, #b5b7c4); }
.color-plane {
  position: relative; height: clamp(66px, 16vw, 135px); border-radius: 6px; cursor: crosshair; touch-action: none;
  background: linear-gradient(transparent, #000), linear-gradient(90deg, #fff, var(--base-hue));
}
.cursor {
  pointer-events: none; position: absolute; width: 11px; height: 11px; transform: translate(-50%, -50%);
  border: 2px solid #fff; border-radius: 50%; box-shadow: 0 0 0 1px #0009;
}
.hue-strip {
  appearance: none; width: 100%; min-width: 0; height: 10px; margin: 2px 0;
  border-radius: 9px; cursor: ew-resize;
  background: linear-gradient(90deg, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
}
.hue-strip::-webkit-slider-thumb {
  appearance: none; width: 13px; height: 13px; border: 2px solid #fff;
  border-radius: 50%; background: transparent; box-shadow: 0 0 0 1px #0009;
}
.hue-strip::-moz-range-thumb {
  width: 10px; height: 10px; border: 2px solid #fff;
  border-radius: 50%; background: transparent; box-shadow: 0 0 0 1px #0009;
}
.swatches {
  display: flex; flex-wrap: nowrap; min-width: 0; gap: 5px; padding: 2px;
  overflow-x: auto; overscroll-behavior-inline: contain;
}
.swatches button, .sample { border: 1px solid #fff4; border-radius: 4px; }
.swatches button { flex: 0 0 22px; height: 22px; padding: 0; cursor: pointer; }
.swatches button[aria-pressed='true'] { outline: 1px solid white; outline-offset: 1px; }
.hex-label { display: grid; grid-template-columns: 17px minmax(0, 1fr); align-items: center; gap: 5px; }
.sample { height: 17px; }
.hex-input {
  min-width: 0; padding: 5px; border: 1px solid #ffffff35; border-radius: 5px;
  color: #fff; background: #141721; font: 11px monospace;
}
</style>
