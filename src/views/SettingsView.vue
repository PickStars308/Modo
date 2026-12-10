<script setup lang="ts">
import { fpsDebugEnabled } from '../lib/fpsDebug';
import { computed, onBeforeUnmount, onMounted, ref, toRaw, watch } from 'vue';
import PlatformIcon from '../components/PlatformIcon.vue';
import { qualitiesFor, qualityIdFor, setQualityFor } from '../lib/quality';
import {
  SHORTCUT_ITEMS,
  comboFromEvent,
  recordingShortcut,
  resetShortcut,
  setShortcut,
  shortcuts,
  type ShortcutAction,
} from '../lib/shortcuts';
import { ACCENTS, applyAccent, getAccent } from '../lib/theme';
import { easterEggEnabled } from '../lib/easterEgg';
import { desktopWallpaperEnabled, desktopWallpaperSupported } from '../lib/desktopWallpaper';
import { syncGlobalShortcuts } from '../lib/globalShortcuts';
import { isMobile } from '../lib/platform';
import { localeMode, pick, t, type LocaleMode } from '../lib/i18n';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  fetchSession,
  kugouLoginStatus,
  kugouLogout,
  logout,
  qishuiLogout,
  qishuiStatus,
  qqLoginStatus,
  qqLogout,
  qqMusicProfile,
  type Session,
} from '../lib/api';
const emit = defineEmits<{ close: [] }>();

const platform = localStorage.getItem('modo.platform') ?? 'netease';
watch(shortcuts, () => { void syncGlobalShortcuts(); }, { deep: true });
const qualities = computed(() => qualitiesFor(platform));
const quality = computed(() => qualityIdFor(platform));
const platforms = [
  { id: 'netease', name: '网易云音乐', keywords: '网易云', mark: '易', supported: true },
  { id: 'qq', name: 'QQ音乐', keywords: 'QQ音乐', mark: 'Q', supported: true },
  { id: 'kugou', name: '酷狗音乐', keywords: '酷狗', mark: '狗', supported: true },
  { id: 'qishui', name: '汽水音乐', keywords: '汽水音乐', mark: '水', supported: false },
] as const;
type PlatformId = (typeof platforms)[number]['id'];
type Account = Pick<Session, 'loggedIn' | 'nickname' | 'avatar' | 'vipType'>;
const accounts = ref<Partial<Record<PlatformId, Account>>>({});
const signingOut = ref<Partial<Record<PlatformId, boolean>>>({});
const accountErrors = ref<Partial<Record<PlatformId, string>>>({});
const loadingAccounts = ref(true);

async function loadAccounts(): Promise<void> {
  const [netease, qq, kugou, qishui] = await Promise.all([
    fetchSession(),
    qqLoginStatus(),
    kugouLoginStatus(),
    qishuiStatus(),
  ]);
  accounts.value.netease = netease;
  accounts.value.qq = qq;
  accounts.value.kugou = {
    loggedIn: kugou.loggedIn,
    nickname: kugou.nickname,
    avatar: kugou.avatar,
    vipType: 0,
  };
  accounts.value.qishui = {
    loggedIn: qishui.loggedIn,
    nickname: qishui.nickname,
    avatar: qishui.avatar,
    vipType: 0,
  };
  if (qq.loggedIn) {
    const profile = await qqMusicProfile();
    if (profile && !signingOut.value.qq && toRaw(accounts.value.qq) === qq) {
      accounts.value.qq = { ...qq, ...profile, nickname: profile.nickname || qq.nickname };
    }
  }
  loadingAccounts.value = false;
}

async function signOut(id: PlatformId): Promise<void> {
  if (signingOut.value[id] || !accounts.value[id]?.loggedIn) return;
  signingOut.value[id] = true;
  accountErrors.value[id] = '';
  try {
    if (id === 'netease') await logout();
    if (id === 'qq') await qqLogout();
    if (id === 'kugou') await kugouLogout();
    if (id === 'qishui') await qishuiLogout();
    delete accounts.value[id];
  } catch {
    accountErrors.value[id] = '退出失败，请重试。';
  } finally {
    signingOut.value[id] = false;
  }
}
const sections = [
  { id: 'platform', name: '平台接入', nameKey: 'settings.section.platform', keywords: '音乐平台 账号 登录 扫码 退出登录 头像 昵称 会员' },
  { id: 'appearance', name: '外观', nameKey: 'settings.section.appearance', keywords: '主题色 颜色 主题' },
  { id: 'general', name: '通用', nameKey: 'settings.section.general', keywords: '播放音质 音质 音频 码率' },
  { id: 'language', name: '语言', nameKey: 'settings.section.language', keywords: '语言 language english 翻译 translate locale' },
  { id: 'shortcuts', name: '快捷键', nameKey: 'settings.section.shortcuts', keywords: '按键 键盘 恢复默认' },
  { id: 'experimental', name: '实验', nameKey: 'settings.section.experimental', keywords: '实验性功能' },
  { id: 'help', name: '帮助', nameKey: 'settings.section.help', keywords: '使用声明 免责 商用' },
  { id: 'credits', name: '鸣谢', nameKey: 'settings.section.credits', keywords: '鸣谢 致谢 开源 credits thanks licence 许可 作者 依赖' },
] as const;
type SectionId = (typeof sections)[number]['id'];
/** Placeholder target for the translation contribution guide. */
const TRANSLATE_URL = 'https://www.baidu.com';

/** Third-party projects MODO is built on; shown in the credits section. */
const CREDITS: { name: string; zh: string; en: string; url: string }[] = [
  { name: 'PickStars', zh: '项目发起与维护', en: 'Project author and maintainer', url: 'https://github.com/PickStars308/Modo' },
  { name: '幸せ.', zh: '', en: '', url: '' },
  { name: '进化路上的贞老师', zh: '', en: '', url: '' },
];

function openCredit(url: string): void {
  void openUrl(url);
}

function languageChoices(): { mode: LocaleMode; label: string }[] {
  return [
    { mode: 'system', label: t('language.system') },
    { mode: 'zh-CN', label: t('language.zh') },
    { mode: 'en', label: t('language.en') },
  ];
}


async function openTranslationGuide(): Promise<void> {
  try {
    await openUrl(TRANSLATE_URL);
  } catch {
    // Opening the browser is best-effort.
  }
}

const availableSections = sections.filter(section => !isMobile || section.id !== 'shortcuts');
const categories = availableSections.filter(section => section.id !== 'help' && section.id !== 'credits');
const SECTION_KEY = 'modo.settings.section';
const savedSection = localStorage.getItem(SECTION_KEY);
const selected = ref<SectionId>(availableSections.find(section => section.id === savedSection)?.id ?? 'platform');
const query = ref('');
const search = computed(() => query.value.trim().toLowerCase());
const includesSearch = (text: string) => text.toLowerCase().includes(search.value);
const matchesSection = (section: (typeof sections)[number]) => includesSearch(section.name + ' ' + section.keywords);
const showDesktopExperiment = computed(() => desktopWallpaperSupported &&
  (!search.value || includesSearch('实验 桌面模式 动态壁纸 沉浸模式 全屏')));
const showFpsExperiment = computed(() => !search.value || includesSearch('实验 帧率 显示 调试 FPS 性能'));
const showEasterEggExperiment = computed(() => !search.value || includesSearch('实验 不要打开 彩蛋 MV'));
const linkedPlatforms = computed(() => platforms.filter(item => {
  if (!accounts.value[item.id]?.loggedIn) return false;
  if (!search.value) return true;
  return includesSearch(item.name + ' ' + item.keywords + ' ' + (accounts.value[item.id]?.nickname ?? ''));
}));
const matchingAccents = computed(() => !search.value || matchesSection(sections[1]) ? ACCENTS
  : ACCENTS.filter(item => includesSearch(item.name)));
const matchingQualities = computed(() => !search.value || matchesSection(sections[2]) ? qualities.value
  : qualities.value.filter(item => includesSearch(item.name + ' ' + item.id + ' ' + item.level)));
const matchingShortcuts = computed(() => matchesSection(sections[3]) ? SHORTCUT_ITEMS
  : SHORTCUT_ITEMS.filter(item => includesSearch(item.label + ' ' + shortcuts[item.action])));
const visibleSections = computed(() => availableSections.filter(section => {
  if (!search.value) return section.id === selected.value;
  if (section.id === 'experimental') return showDesktopExperiment.value || showEasterEggExperiment.value || showFpsExperiment.value;
  if (matchesSection(section)) return true;
  if (section.id === 'platform') return linkedPlatforms.value.length > 0;
  if (section.id === 'appearance') return matchingAccents.value.length > 0;
  if (section.id === 'general') return matchingQualities.value.length > 0;
  return section.id === 'shortcuts' && matchingShortcuts.value.length > 0;
}));

function selectSection(id: SectionId): void {
  stopRecording();
  query.value = '';
  selected.value = id;
  localStorage.setItem(SECTION_KEY, id);
}

function resetOne(action: ShortcutAction): void {
  stopRecording();
  resetShortcut(action);
}

function selectQuality(id: string): void {
  setQualityFor(platform, id);
}

const recording = ref<ShortcutAction | null>(null);
const shortcutConflict = ref('');

function startRecording(action: ShortcutAction): void {
  shortcutConflict.value = '';
  recording.value = action;
  recordingShortcut.value = true;
}

function stopRecording(): void {
  shortcutConflict.value = '';
  recording.value = null;
  recordingShortcut.value = false;
}

function onShortcutKey(event: KeyboardEvent): void {
  if (!recording.value) return;
  event.preventDefault();
  if (event.key === 'Escape') {
    stopRecording();
    return;
  }
  const combo = comboFromEvent(event);
  if (!combo) return;
  const conflict = SHORTCUT_ITEMS.find(item => item.action !== recording.value &&
    (item.action === 'refresh' || recording.value === 'refresh') &&
    shortcuts[item.action] === combo);
  if (conflict) {
    shortcutConflict.value = `${combo} 已绑定「${conflict.label}」`;
    return;
  }
  setShortcut(recording.value, combo);
  stopRecording();
}

function goBack(): void {
  emit('close');
}

function onKeydown(event: KeyboardEvent): void {
  if (isMobile) return;
  if (recording.value) {
    onShortcutKey(event);
    return;
  }
  if (event.key !== 'Escape') return;
  event.preventDefault();
  if (query.value) query.value = '';
  else goBack();
}
const accent = ref(getAccent());

function choose(value: string): void {
  accent.value = value;
  applyAccent(value);
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown);
  void loadAccounts();
  void syncGlobalShortcuts();
});

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown);
  if (recording.value) stopRecording();
});
</script>

<template>
  <div
    class="group grid min-h-0 flex-1 max-[640px]:grid-cols-[minmax(0,1fr)] max-[640px]:grid-rows-[auto_minmax(0,1fr)]"
    :class="isMobile ? 'settings-compact min-[641px]:grid-cols-[minmax(115px,25%)_minmax(0,1fr)]' : 'min-[641px]:grid-cols-[minmax(192px,234px)_minmax(0,1fr)]'">
    <aside class="flex min-h-0 flex-col gap-[10px] overflow-auto border-b border-white/10 px-3.5 py-2.5 lg:border-b-0
      lg:border-r lg:px-3.5 lg:pb-4 lg:pt-[22px]">
      <input v-model="query" type="search" class="w-full rounded-lg border border-white/9 bg-white/4 px-[11px] py-[9px] text-[13px] text-ink placeholder:text-white/55 focus:outline-none focus-visible:outline-none
        group-[.settings-compact]:text-[11px]" :aria-label="t('settings.searchPlaceholder')"
        :placeholder="t('settings.searchPlaceholder')" @focus="stopRecording" />
      <nav class="grid gap-1 max-[640px]:flex max-[640px]:flex-wrap" :aria-label="t('settings.categories')">
        <div v-for="section in categories" :key="section.id" role="button" tabindex="0" class="cursor-pointer rounded-lg border-0 bg-transparent px-3 py-[9px] text-left text-[13px] text-inherit
            hover:bg-white/5 group-[.settings-compact]:px-[7px]
            group-[.settings-compact]:py-[5px] group-[.settings-compact]:text-[11px]"
          :aria-current="!search && selected === section.id ? 'page' : undefined" @click="selectSection(section.id)"
          @keydown.enter.prevent="selectSection(section.id)">{{ t(section.nameKey) }}</div>
      </nav>
      <div class="mt-auto flex flex-col gap-1 max-[640px]:flex-row max-[640px]:gap-2">
        <div role="button" tabindex="0" class="cursor-pointer rounded-lg border-0 bg-transparent px-3 py-[9px] text-left text-[13px] text-inherit
          hover:bg-white/5 group-[.settings-compact]:px-[7px] group-[.settings-compact]:py-[5px]
          group-[.settings-compact]:text-[11px]" :aria-current="!search && selected === 'help' ? 'page' : undefined"
          @click="selectSection('help')" @keydown.enter.prevent="selectSection('help')">{{ t('settings.help') }}</div>
        <div role="button" tabindex="0" class="cursor-pointer rounded-lg border-0 bg-transparent px-3 py-[9px] text-left text-[13px] text-inherit
          hover:bg-white/5 group-[.settings-compact]:px-[7px] group-[.settings-compact]:py-[5px]
          group-[.settings-compact]:text-[11px]" :aria-current="!search && selected === 'credits' ? 'page' : undefined"
          @click="selectSection('credits')" @keydown.enter.prevent="selectSection('credits')">{{
            t('settings.section.credits') }}</div>
      </div>
    </aside>

    <main class="min-w-0 overflow-auto">
      <div
        class="mx-auto max-w-[850px] p-[clamp(18px,4vw,44px)] group-[.settings-compact]:p-3 [&>section+section]:mt-3 [&>section+section]:border-t [&>section+section]:border-white/8 [&>section+section]:pt-3">
        <header class="mb-5 flex items-center justify-between gap-3 group-[.settings-compact]:mb-2.5 max-[640px]:mb-3">
          <h1 tabindex="-1" autofocus
            class="m-0 text-2xl font-[650] outline-none group-[.settings-compact]:text-[18px] max-[640px]:text-xl">{{
              search ? t('settings.searchResults') : t(visibleSections[0]?.nameKey ?? '') }}</h1>
          <button type="button" class="self-start cursor-pointer rounded-lg border-0 bg-transparent px-3 py-[9px] text-left text-xs text-inherit
            hover:bg-white/5" :aria-label="t('settings.close')" :title="t('settings.close')" @click="goBack">
            <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round"
              aria-hidden="true">
              <path d="m6 6 12 12M18 6 6 18" />
            </svg>
          </button>
        </header>
        <p v-if="search && !visibleSections.length" class="text-sm text-ink-dim">{{ t('settings.noResults') }}</p>
        <section v-for="section in visibleSections" :key="section.id" :class="section.id === 'platform'
          ? 'flex flex-col gap-3'
          : 'flex flex-col gap-[18px]'">
          <h2 v-if="search" class="m-0 text-sm font-[650]">{{ t(section.nameKey) }}</h2>

          <div v-if="section.id === 'platform'" class="flex flex-col gap-3">
            <div v-if="loadingAccounts" class="flex flex-wrap items-center gap-3 px-1 py-2">
              <span class="h-9 w-9 shrink-0 animate-pulse rounded-full bg-white/10"></span>
              <div class="min-w-0 flex-1 space-y-2">
                <span class="block h-3 w-24 animate-pulse rounded bg-white/10"></span>
                <span class="block h-2.5 w-16 animate-pulse rounded bg-white/6"></span>
              </div>
            </div>
            <p v-else-if="!linkedPlatforms.length" class="m-0 text-xs opacity-65 group-[.settings-compact]:text-[10px]">
              还没有接入任何平台。</p>
            <template v-else>
              <article v-for="item in linkedPlatforms" :key="item.id"
                class="flex flex-wrap items-center gap-3 px-1 py-2 [&+&]:border-t [&+&]:border-white/7 [&+&]:pt-3">
                <img v-if="accounts[item.id]?.avatar" :src="accounts[item.id]?.avatar" alt=""
                  class="h-9 w-9 flex-none rounded-full object-cover" />
                <PlatformIcon v-else :platform="item.id" :mark="item.mark"
                  class="h-9 w-9 flex-none rounded-full object-cover grid place-items-center bg-white/7 text-[13px]" />
                <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                  <p class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px] truncate">{{
                    accounts[item.id]?.nickname || '已登录' }}</p>
                  <p
                    class="mb-0 mt-[7px] flex items-center gap-1 text-xs opacity-65 group-[.settings-compact]:text-[10px]">
                    <span>{{ item.name }}</span>
                    <span v-if="(accounts[item.id]?.vipType ?? 0) > 0">· 会员</span>
                  </p>
                </div>
                <div role="button" tabindex="0"
                  class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/12 bg-transparent px-[11px] py-[7px] text-xs text-inherit no-underline hover:border-white/33 hover:bg-white/7 aria-pressed:border-white/33 aria-pressed:bg-white/7 group-[.settings-compact]:text-[11px]"
                  :aria-disabled="signingOut[item.id]" @click="signOut(item.id)"
                  @keydown.enter.prevent="signOut(item.id)">
                  {{ signingOut[item.id] ? '退出中…' : '退出登录' }}
                </div>
                <p v-if="accountErrors[item.id]" class="m-0 basis-full text-[11px] text-[#f56c6c]" role="alert">{{
                  accountErrors[item.id] }}</p>
              </article>
            </template>
          </div>

          <div v-else-if="section.id === 'appearance'">
            <p class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px]">主题色</p>
            <div class="mt-3 flex flex-wrap gap-2">
              <div v-for="item in matchingAccents" :key="item.value" role="button" tabindex="0" class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/12 bg-transparent px-[11px]
                  py-[7px] text-xs text-inherit no-underline hover:border-white/33 hover:bg-white/7
                  aria-pressed:border-white/33 aria-pressed:bg-white/7 group-[.settings-compact]:text-[11px]"
                :aria-pressed="accent === item.value" @click="choose(item.value)"
                @keydown.enter.prevent="choose(item.value)">
                <span class="h-3 w-3 rounded-full" :style="{ backgroundColor: item.value }"></span>{{ item.name }}
              </div>
            </div>
          </div>

          <div v-else-if="section.id === 'general'">
            <p class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px]">播放音质</p>
            <div class="mt-3 flex flex-wrap gap-2">
              <div v-for="item in matchingQualities" :key="item.id" role="button" tabindex="0" class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/12 bg-transparent px-[11px]
                  py-[7px] text-xs text-inherit no-underline hover:border-white/33 hover:bg-white/7
                  aria-pressed:border-white/33 aria-pressed:bg-white/7 group-[.settings-compact]:text-[11px]"
                :aria-pressed="quality === item.id" @click="selectQuality(item.id)"
                @keydown.enter.prevent="selectQuality(item.id)">{{ item.name }}</div>
            </div>
            <p class="mb-0 mt-[7px] text-xs opacity-65 group-[.settings-compact]:text-[10px]">可用音质取决于当前平台和账号权益。</p>
          </div>

          <template v-else-if="section.id === 'shortcuts'">
            <div v-for="item in matchingShortcuts" :key="item.action"
              class="flex flex-wrap items-center justify-between gap-2.5 [&+&]:mt-2 [&+&]:border-t [&+&]:border-white/7 [&+&]:pt-2">
              <span class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px]">{{ item.label }}</span>
              <div class="flex items-center gap-2">
                <div role="button" tabindex="0" class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-white/12 bg-transparent px-[11px]
                  py-[7px] text-xs text-inherit no-underline hover:border-white/33 hover:bg-white/7
                  aria-pressed:border-white/33 aria-pressed:bg-white/7 group-[.settings-compact]:text-[11px]"
                  @click="startRecording(item.action)" @keydown.enter.prevent="startRecording(item.action)">
                  {{ recording === item.action ? '请按下快捷键…' : shortcuts[item.action] }}
                </div>
                <div role="button" tabindex="0" class="grid h-7 w-7 shrink-0 place-items-center rounded-lg border border-white/10 text-ink-faint transition
                    hover:bg-white/6 hover:text-ink" aria-label="恢复默认" title="恢复默认" @click="resetOne(item.action)"
                  @keydown.enter.prevent="resetOne(item.action)">
                  <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24"
                    aria-hidden="true">
                    <path d="M4 10a8 8 0 1 1 2.3 5.7M4 4v6h6" />
                  </svg>
                </div>
              </div>
              <p v-if="recording === item.action && shortcutConflict" class="m-0 basis-full text-xs text-[#f56c6c]"
                role="alert">
                {{ shortcutConflict }}
              </p>
            </div>
          </template>

          <div v-else-if="section.id === 'experimental'">
            <label v-if="showDesktopExperiment"
              class="flex flex-wrap items-center justify-between gap-2.5 cursor-pointer">
              <span>
                <span class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px] block">桌面模式</span>
                <span
                  class="mb-0 mt-[7px] text-xs opacity-65 group-[.settings-compact]:text-[10px] block">进入空间模式的沉浸界面时，将画面显示为动态壁纸。</span>
              </span>
              <input v-model="desktopWallpaperEnabled" type="checkbox" role="switch" class="relative m-0 h-6 w-11 flex-none cursor-pointer appearance-none rounded-full border-0 bg-white/12
                transition-colors duration-160 checked:bg-[var(--accent)] before:absolute before:inset-y-0.5
                before:left-0.5 before:w-5 before:rounded-full before:bg-white before:shadow-[0_1px_3px_#0005]
                before:content-[''] before:transition-transform before:duration-160 checked:before:translate-x-5
                checked:before:bg-[#292731] focus-visible:outline-2 focus-visible:outline-[var(--accent)]
                focus-visible:outline-offset-3" aria-label="桌面模式"
                @keydown.enter.prevent="desktopWallpaperEnabled = !desktopWallpaperEnabled" />
            </label>
            <label v-if="showEasterEggExperiment"
              class="flex flex-wrap items-center justify-between gap-2.5 cursor-pointer"
              :class="{ 'mt-4 border-t border-white/10 pt-4': showDesktopExperiment }">
              <span>
                <span class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px] block">{{
                  easterEggEnabled ?
                    '已经打开了' : '不要打开' }}</span>
                <span class="mb-0 mt-[7px] text-xs opacity-65 group-[.settings-compact]:text-[10px] block">{{
                  easterEggEnabled ?
                    '你再去主页试试看呢。' : '真的不要打开。' }}</span>
              </span>
              <input v-model="easterEggEnabled" type="checkbox" role="switch" class="relative m-0 h-6 w-11 flex-none cursor-pointer appearance-none rounded-full border-0 bg-white/12
                transition-colors duration-160 checked:bg-[var(--accent)] before:absolute before:inset-y-0.5
                before:left-0.5 before:w-5 before:rounded-full before:bg-white before:shadow-[0_1px_3px_#0005]
                before:content-[''] before:transition-transform before:duration-160 checked:before:translate-x-5
                checked:before:bg-[#292731] focus-visible:outline-2 focus-visible:outline-[var(--accent)]
                focus-visible:outline-offset-3" aria-label="不要打开"
                @keydown.enter.prevent="easterEggEnabled = !easterEggEnabled" />
            </label>
            <label v-if="showFpsExperiment"
              class="mt-4 border-t border-white/10 pt-4 flex flex-wrap items-center justify-between gap-2.5 cursor-pointer">
              <span>
                <span class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px] block">帧率显示调试</span>
                <span class="mb-0 mt-[7px] text-xs opacity-65 group-[.settings-compact]:text-[10px] block">在左上角显示页面
                  FPS，便于观察运行流畅度。</span>
              </span>
              <input v-model="fpsDebugEnabled" type="checkbox" role="switch" class="relative m-0 h-6 w-11 flex-none cursor-pointer appearance-none rounded-full border-0 bg-white/12
                transition-colors duration-160 checked:bg-[var(--accent)] before:absolute before:inset-y-0.5
                before:left-0.5 before:w-5 before:rounded-full before:bg-white before:shadow-[0_1px_3px_#0005]
                before:content-[''] before:transition-transform before:duration-160 checked:before:translate-x-5
                checked:before:bg-[#292731] focus-visible:outline-2 focus-visible:outline-[var(--accent)]
                focus-visible:outline-offset-3" aria-label="帧率显示调试"
                @keydown.enter.prevent="fpsDebugEnabled = !fpsDebugEnabled" />
            </label>
          </div>
          <div v-else-if="section.id === 'language'" class="flex flex-col gap-[14px]">
            <p class="m-0 text-xs opacity-65 group-[.settings-compact]:text-[10px]">{{ t('language.desc') }}</p>
            <div class="flex flex-col gap-1" role="radiogroup" :aria-label="t('settings.section.language')">
              <label v-for="option in languageChoices()" :key="option.mode"
                class="flex cursor-pointer flex-wrap items-center justify-between gap-2.5 rounded-lg px-1.5 py-[7px] hover:bg-white/5">
                <span class="text-[13px] font-semibold group-[.settings-compact]:text-[11px]">
                  {{ option.label }}
                </span>
                <input v-model="localeMode" type="radio" name="modo-locale" :value="option.mode"
                  class="h-4 w-4 flex-none cursor-pointer accent-[var(--accent)]" />
              </label>
            </div>
            <div class="border-t border-white/10 pt-[14px]">
              <button type="button"
                class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg border-0 bg-transparent px-1.5 py-[7px] text-left text-[13px] font-semibold text-inherit hover:bg-white/5 group-[.settings-compact]:text-[11px]"
                @click="openTranslationGuide">
                <span>{{ t('language.translate') }}</span>
                <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24"
                  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M7 17 17 7M9 7h8v8" />
                </svg>
              </button>
              <p class="m-0 mt-1 text-xs opacity-65 group-[.settings-compact]:text-[10px]">{{
                t('language.translateHint') }}</p>
            </div>
          </div>
          <div v-else-if="section.id === 'credits'" class="flex flex-col gap-[14px]">
            <p class="m-0 text-xs opacity-65 group-[.settings-compact]:text-[10px]">{{ t('credits.intro') }}</p>
            <div class="flex flex-col">
              <button v-for="item in CREDITS" :key="item.name" type="button"
                class="flex w-full cursor-pointer items-center justify-between gap-2 rounded-lg border-0 bg-transparent px-1.5 py-[7px] text-left text-inherit hover:bg-white/5"
                @click="openCredit(item.url)">
                <span class="flex min-w-0 flex-col">
                  <span class="text-[13px] font-semibold group-[.settings-compact]:text-[11px]">{{ item.name }}</span>
                  <span class="mt-[3px] text-xs opacity-65 group-[.settings-compact]:text-[10px]">{{ pick(item.zh,
                    item.en)
                  }}</span>
                </span>
                <svg class="h-3.5 w-3.5 flex-none fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24"
                  stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M7 17 17 7M9 7h8v8" />
                </svg>
              </button>
            </div>
            <p class="m-0 border-t border-white/10 pt-[14px] text-xs opacity-65 group-[.settings-compact]:text-[10px]">
              {{
                t('credits.legal') }}</p>
          </div>
          <div v-else>
            <div class="flex flex-wrap items-center justify-between gap-2.5">
              <div>
                <p class="m-0 text-[13px] font-semibold group-[.settings-compact]:text-[11px]">使用声明</p>
                <p class="mb-0 mt-[7px] text-xs opacity-65 group-[.settings-compact]:text-[10px]">
                  平台接入用于在本地播放你自己账号有权访问的内容，不提供绕过付费、绕过会员限制或破解音质的功能。你与各音乐平台之间的用户协议、版权与会员规则依然完全适用，本许可证不对其作任何增减；音乐、歌词与封面的版权归各自权利人所有。
                </p>
              </div>
            </div>
          </div>
        </section>
      </div>
    </main>
  </div>
</template>
