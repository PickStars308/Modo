<script setup lang="ts">
import logoMark from '../assets/logo-mark.png';
import { closeWindow, minimizeWindow, toggleMaximizeWindow } from '../lib/window';

defineProps<{ maximized?: boolean; title?: string; fullscreen?: boolean }>();
const emit = defineEmits<{ (event: 'toggle-fullscreen'): void }>();
</script>

<template>
  <header class="flex h-[50px] shrink-0 select-none items-center gap-3 pl-4 text-ink-dim">
    <div class="flex h-full items-center gap-2.5 pr-2" data-tauri-drag-region>
      <img :src="logoMark" alt="" class="h-5 w-auto opacity-95" aria-hidden="true" />
      <span class="text-[15px] font-medium tracking-[0.01em] text-ink/85" data-tauri-drag-region>{{ title ?? 'MODO'
        }}</span>
    </div>

    <div class="h-full flex-1" data-tauri-drag-region @dblclick="fullscreen || toggleMaximizeWindow()"></div>

    <div class="flex h-full">
      <div role="button" tabindex="0" class="win-btn" aria-label="最小化" title="最小化" @click="minimizeWindow()">
        <svg class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 5h8" />
        </svg>
      </div>
      <div role="button" tabindex="0" class="win-btn" :aria-label="fullscreen ? '退出全屏' : '全屏'"
        :title="fullscreen ? '退出全屏 (F11)' : '全屏 (F11)'" @click="emit('toggle-fullscreen')">
        <svg v-if="fullscreen" class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M4 1v3H1M6 1v3h3M4 9V6H1M6 9V6h3" />
        </svg>
        <svg v-else class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 4V1h3M9 4V1H6M1 6v3h3M9 6v3H6" />
        </svg>
      </div>
      <div role="button" tabindex="0" class="win-btn transition-opacity" :class="{ 'pointer-events-none opacity-35': fullscreen }" :aria-disabled="fullscreen" :aria-label="maximized ? '还原' : '最大化'" :title="fullscreen ? '全屏中不可用' : (maximized ? '还原' : '最大化')""
        @click="fullscreen || toggleMaximizeWindow()">
        <svg v-if="maximized" class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10"
          aria-hidden="true">
          <rect x="2.5" y="0.5" width="7" height="7" rx="1" />
          <rect x="0.5" y="2.5" width="7" height="7" rx="1" />
        </svg>
        <svg v-else class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10" aria-hidden="true">
          <rect x="0.5" y="0.5" width="9" height="9" rx="1.5" />
        </svg>
      </div>
      <div role="button" tabindex="0" class="win-btn hover:bg-[#c42b1c] hover:text-white" aria-label="关闭" title="关闭"
        @click="closeWindow()">
        <svg class="h-3 w-3 fill-none stroke-current [stroke-width:1]" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 1l8 8M9 1l-8 8" />
        </svg>
      </div>
    </div>
  </header>
</template>
