<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from '../lib/liquidGlassSurface';
const props = defineProps<{ open: boolean; title: string; side?: 'left' | 'right'; wide?: boolean; expanded?: boolean; noScroll?: boolean }>();
const emit = defineEmits<{ close: [] }>();
</script>

<template>
  <Teleport to="body">
    <Transition name="drawer">
      <div v-if="open" class="drawer-overlay fixed inset-0 z-50 flex p-3"
        :class="side === 'left' ? 'drawer-left justify-start' : 'justify-end'" @click.self="emit('close')">
        <aside v-liquid-glass class="drawer-panel relative flex min-h-0 flex-col overflow-hidden rounded-[26px] border border-white/12 bg-white/10 p-4"
          :class="expanded ? 'drawer-panel-expanded' : wide ? 'drawer-panel-wide' : 'w-[min(260px,calc(100vw-24px))] sm:w-[300px]'"
          role="dialog" aria-modal="true" :aria-label="title" @keydown.esc.stop.prevent="emit('close')">
          <header class="mb-1 flex shrink-0 items-center justify-between">
            <h2 class="m-0 text-[11px] font-normal tracking-[0.2em] text-ink-faint">{{ title }}</h2>
            <button type="button" class="grid h-7 w-7 place-items-center rounded-full border-0 bg-transparent p-0 text-ink-dim transition hover:bg-white/10 hover:text-ink"
              aria-label="关闭" @click="emit('close')">
              <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.8]" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M6 6l12 12M18 6L6 18" />
              </svg>
            </button>
          </header>
        <div class="flex min-h-0 flex-1 flex-col gap-1.5 overflow-x-hidden overscroll-contain"
          :class="noScroll ? 'overflow-hidden' : 'touch-pan-y overflow-y-auto'">
            <slot />
          </div>
        </aside>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.drawer-overlay {
  --drawer-offset: 28px;
  background: rgb(0 0 0 / 45%);
  border-radius: var(--window-radius, 30px);
  overflow: hidden;
}
.drawer-left { --drawer-offset: -28px; }
.drawer-panel { box-sizing: border-box; }
.drawer-panel-expanded { width: 100%; }
.drawer-panel-wide { width: min(max(60%, 560px), calc(100vw - 24px)); }
@media (max-width: 720px) {
  .drawer-panel-wide { width: calc(100vw - 24px); padding: 10px; }
}
.drawer-enter-active, .drawer-leave-active { transition: opacity 240ms ease; }
.drawer-enter-active .drawer-panel, .drawer-leave-active .drawer-panel {
  transition: transform 240ms cubic-bezier(.22, 1, .36, 1);
}
.drawer-enter-from, .drawer-leave-to { opacity: 0; }
.drawer-enter-from .drawer-panel, .drawer-leave-to .drawer-panel { transform: translateX(var(--drawer-offset)); }
@media (prefers-reduced-motion: reduce) {
  .drawer-enter-active, .drawer-leave-active,
  .drawer-enter-active .drawer-panel, .drawer-leave-active .drawer-panel { transition: none; }
}
</style>
