<script setup lang="ts">
import { computed } from 'vue';
import { useRoute } from 'vue-router';

const route = useRoute();
const title = computed(() => String(route.meta.title ?? '音乐库'));
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col overflow-auto px-[30px] py-[26px] max-[720px]:px-[18px] max-[720px]:py-5">
    <header>
      <h1 class="mb-1.5 text-[22px] font-semibold tracking-[0.01em]">{{ title }}</h1>
      <p class="m-0 text-xs text-ink-dim">先从模板跑通，界面稍后替换。</p>
    </header>

    <div class="flex flex-1 flex-col items-center justify-center gap-2.5 py-10 text-center">
      <div
        class="relative mb-1.5 grid h-24 w-24 place-items-center rounded-full bg-[#15151a] shadow-[inset_0_0_0_1px_rgba(255,255,255,0.06),0_18px_40px_rgba(0,0,0,0.45)]"
        aria-hidden="true">
        <div class="h-[86%] w-[86%] rounded-full bg-[#26262c]"></div>
        <div class="absolute h-1.5 w-1.5 rounded-full bg-white/90"></div>
      </div>
      <p class="m-0 text-[15px] text-ink">这里还没有音乐</p>
      <p class="m-0 max-w-[34em] text-xs leading-[1.7] text-ink-dim">
        把歌曲拖进来，或者点击“添加文件夹”开始整理你的音乐库。
      </p>
      <div role="button" tabindex="0"
        class="mt-2 border-0 rounded-full bg-[linear-gradient(135deg,#ffffff,var(--accent))] px-[18px] py-[9px] text-[13px] text-[#101014] transition hover:brightness-105 active:scale-95">
        添加文件夹
      </div>
    </div>
  </div>
</template>
