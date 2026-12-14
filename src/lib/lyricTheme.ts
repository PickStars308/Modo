import { invoke } from '@tauri-apps/api/core';
import { computed, ref, watch, type Ref } from 'vue';

export interface LyricThemeItem {
  id: string;
  name: string;
}

export const LYRIC_THEMES: LyricThemeItem[] = [
  { id: 'ripple', name: '音域回响' },
  { id: 'flight', name: '穿行' },
  { id: 'cover-scan', name: '3D封面' },
  { id: 'retro-future', name: '复古未来' },
  { id: 'code-rain', name: '代码雨' },
  { id: 'sword-lake', name: '剑影湖' },
  { id: 'neon-terminal', name: '霓虹终端' },
  { id: 'arc-weld', name: '电弧焊' },
  { id: 'rail', name: '烟火夜行' },
  { id: 'ink', name: '墨染' },
  { id: 'book', name: '书页' },
  { id: 'backlight', name: '流光' },
  { id: 'nightmarket', name: '雨中夜市' },
  { id: 'christmas', name: '环绕' },
  { id: 'geometry', name: '几何' },
  { id: 'starfield', name: '丁达尔' },
  { id: 'blob', name: '游色' },
  { id: 'contour', name: '异色靶心' },
  { id: 'wisteria', name: '紫藤长廊' },
  { id: 'snow-writing', name: '雪落成文' },
  { id: 'star-vortex', name: '星涡' },
];

const KEY = 'modo.lyrictheme';
export const DEFAULT_LYRIC_THEME = 'backlight';
const FLOW_STYLE_KEY = 'modo.flowLyricStyle';
export const FLOW_LYRIC_STYLES = [
  { id: 'classic', name: '经典' },
  { id: 'clock', name: '时钟' },
  { id: 'kinetic', name: '动态排版' },
  { id: 'flow', name: '流光逐字' },
] as const;
export type FlowLyricStyle = (typeof FLOW_LYRIC_STYLES)[number]['id'];
const stored = localStorage.getItem(KEY);
const previousStyle = stored === 'clock' || stored === 'kinetic' || stored === 'classic' ? stored : undefined;
const initialTheme = LYRIC_THEMES.find(item => item.id === stored)?.id ?? DEFAULT_LYRIC_THEME;
export const flowLyricStyle = ref<FlowLyricStyle>(
  previousStyle ?? FLOW_LYRIC_STYLES.find(item => item.id === localStorage.getItem(FLOW_STYLE_KEY))?.id ?? 'flow',
);
if (stored && stored !== initialTheme) {
  localStorage.setItem(KEY, initialTheme);
  if (previousStyle) localStorage.setItem(FLOW_STYLE_KEY, previousStyle);
}

export function setFlowLyricStyle(style: FlowLyricStyle): void {
  flowLyricStyle.value = style;
  localStorage.setItem(FLOW_STYLE_KEY, style);
}

export const lyricTheme = ref(initialTheme);

const backgroundTheme = 'global';
const backgroundSwitchKey = 'modo.globalCustomBackgroundEnabled';
const savedBackgroundSwitch = localStorage.getItem(backgroundSwitchKey);
export const customBackground = ref<{ sources: string[]; revision: number }>();
const backgroundEnabled = ref<boolean | undefined>(
  savedBackgroundSwitch === null ? undefined : savedBackgroundSwitch === 'true',
);
export const customBackgroundEnabled = computed(() => backgroundEnabled.value ?? Boolean(customBackground.value?.sources.length));

const backgroundAppliedKey = 'modo.customBackgroundApplied';
const backgroundApplied = ref(localStorage.getItem(backgroundAppliedKey) !== 'false');
export const customBackgroundApplied = computed(() => backgroundApplied.value && Boolean(customBackground.value?.sources.length));

export function setCustomBackgroundApplied(applied: boolean): void {
  backgroundApplied.value = applied;
  localStorage.setItem(backgroundAppliedKey, String(applied));
}

export function setCustomBackgroundEnabled(enabled: boolean): void {
  backgroundEnabled.value = enabled;
  localStorage.setItem(backgroundSwitchKey, String(enabled));
}

async function readBackground(theme: string): Promise<string> {
  return (await invoke<string | null>('load_custom_bg', { theme })) ?? '';
}

export async function readCustomBackground(): Promise<string[]> {
  const stored = await readBackground(backgroundTheme);
  if (!stored) return [];
  if (!stored.startsWith('[')) return [stored];
  return JSON.parse(stored) as string[];
}

const backgroundImageKey = 'modo.customBackgroundImage';
const storedImage = localStorage.getItem(backgroundImageKey);
export const customBackgroundImage = ref<number | null>(storedImage === null ? null : Number(storedImage));

export function setCustomBackgroundImage(index: number | null): void {
  customBackgroundImage.value = index;
  if (index === null) localStorage.removeItem(backgroundImageKey);
  else localStorage.setItem(backgroundImageKey, String(index));
}

const backgroundIntervalKey = 'modo.customBackgroundInterval';
export const customBackgroundInterval = ref(Number(localStorage.getItem(backgroundIntervalKey)) || 10);

export function setCustomBackgroundInterval(seconds: number): void {
  if (!Number.isFinite(seconds) || seconds < 1 || seconds > 3600) return;
  customBackgroundInterval.value = Math.round(seconds);
  localStorage.setItem(backgroundIntervalKey, String(customBackgroundInterval.value));
}

export const BACKGROUND_TRANSITIONS = [
  { id: 'fade', name: '渐隐渐显' },
  { id: 'blinds', name: '百叶窗' },
  { id: 'wipe', name: '横向揭幕' },
  { id: 'iris', name: '圆形扩散' },
  { id: 'zoom', name: '轻推镜头' },
  { id: 'slide', name: '向上滑入' },
] as const;
export type BackgroundTransition = typeof BACKGROUND_TRANSITIONS[number]['id'];
const backgroundRandomKey = 'modo.customBackgroundRandomAnimation';
const backgroundTransitionKey = 'modo.customBackgroundTransition';
const storedTransition = localStorage.getItem(backgroundTransitionKey);
export const randomBackgroundTransition = ref(localStorage.getItem(backgroundRandomKey) !== 'false');
export const backgroundTransition = ref<BackgroundTransition>(
  BACKGROUND_TRANSITIONS.find(option => option.id === storedTransition)?.id ?? 'fade',
);
watch(randomBackgroundTransition, enabled => localStorage.setItem(backgroundRandomKey, String(enabled)));
watch(backgroundTransition, id => localStorage.setItem(backgroundTransitionKey, id));

export function useBackgroundSlideshow(
  sources: Ref<string[]>, seconds: Ref<number>, random: Ref<boolean>, preferred: Ref<BackgroundTransition>,
) {
  const index = ref(0);
  const effect = ref<BackgroundTransition>();
  watch(sources, () => {
    index.value = 0;
    effect.value = undefined;
  });
  watch([sources, seconds], ([items, interval], _, onCleanup) => {
    if (items.length < 2) return;
    const timer = window.setInterval(() => {
      if (random.value) {
        const choices = BACKGROUND_TRANSITIONS.filter(option => option.id !== effect.value);
        effect.value = choices[Math.floor(Math.random() * choices.length)].id;
      } else {
        effect.value = preferred.value;
      }
      index.value = (index.value + 1) % items.length;
    }, interval * 1000);
    onCleanup(() => window.clearInterval(timer));
  }, { immediate: true });
  return { source: computed(() => sources.value[index.value] ?? ''), effect };
}

let backgroundLoad: Promise<void> | undefined;
export function loadCustomBackground(): Promise<void> {
  if (customBackground.value) return Promise.resolve();
  return backgroundLoad ??= (async () => {
    let sources = await readCustomBackground();
    if (!sources.length && savedBackgroundSwitch === null) {
      let previous: Record<string, boolean> = {};
      try {
        previous = JSON.parse(localStorage.getItem('modo.customBackgroundEnabled') ?? '{}') ?? {};
      } catch {
              }
      const themes = [...new Set([lyricTheme.value, ...LYRIC_THEMES.map(theme => theme.id)])];
      for (const theme of themes) {
        const source = await readBackground(theme);
        if (!source) continue;
        sources = [source];
        await invoke('save_custom_bg', { theme: backgroundTheme, dataUrl: source });
        if (backgroundEnabled.value === undefined) setCustomBackgroundEnabled(previous[theme] ?? true);
        break;
      }
    }
    customBackground.value = { sources, revision: 0 };
  })().finally(() => { backgroundLoad = undefined; });
}

function updateCustomBackground(sources: string[]): void {
  customBackground.value = { sources, revision: (customBackground.value?.revision ?? 0) + 1 };
}

export async function saveCustomBackground(sources: string[]): Promise<void> {
  await backgroundLoad;
  const dataUrl = sources.length === 1 ? sources[0] : JSON.stringify(sources);
  await invoke('save_custom_bg', { theme: backgroundTheme, dataUrl });
  updateCustomBackground(sources);
}


interface LyricGlow {
  enabled: boolean;
  mode: 'cover' | 'custom';
  color: string;
  perCharacter: boolean;
}

const GLOW_KEY = 'modo.lyricGlow';
const GLOW_DEFAULT_ON = ['ripple', 'flight', 'rail', 'backlight', 'nightmarket', 'christmas', 'starfield', 'sword-lake', 'star-vortex'];
function loadGlowSettings(): Record<string, Partial<LyricGlow>> {
  try {
    return JSON.parse(localStorage.getItem(GLOW_KEY) ?? '{}') ?? {};
  } catch {
    return {};
  }
}
const glowSettings = ref(loadGlowSettings());
const legacyRailColor = localStorage.getItem('modo.railLyricGlowColor') ?? '';
const legacyRail = {
  enabled: localStorage.getItem('modo.railLyricGlow') !== '0',
  mode: localStorage.getItem('modo.railLyricGlowMode') === 'custom' ? 'custom' : 'cover',
  color: /^#[\da-f]{6}$/i.test(legacyRailColor) ? legacyRailColor : '#ff9055',
} as const;

export function getLyricGlow(theme: string, style = flowLyricStyle.value): LyricGlow {
  return {
    enabled: GLOW_DEFAULT_ON.includes(theme) && (theme !== 'backlight' || style !== 'clock'),
    mode: 'cover',
    color: theme === 'rail' ? '#ff9055' : theme === 'star-vortex' ? '#ffe2a0' : '#b9d2ff',
    perCharacter: theme === 'starfield' || theme === 'christmas' || (theme === 'backlight' && style === 'flow'),
    ...(theme === 'rail' ? legacyRail : undefined),
    ...glowSettings.value[theme],
  };
}

export function setLyricGlow(update: Partial<LyricGlow>): void {
  const id = lyricTheme.value;
  glowSettings.value[id] = { ...glowSettings.value[id], ...update };
  localStorage.setItem(GLOW_KEY, JSON.stringify(glowSettings.value));
}

export function resolveGlowColor(settings: LyricGlow, cover?: string): string {
  if (!settings.enabled) return '';
  if (settings.mode === 'custom' || !cover || !/^#[\da-f]{6}$/i.test(cover)) return settings.color;
  const channels = [1, 3, 5].map(offset => parseInt(cover.slice(offset, offset + 2), 16));
  const lift = Math.max(0, 150 - Math.max(...channels));
  return `rgb(${channels.map(channel => channel + lift).join(', ')})`;
}

export function setLyricTheme(id: string): void {
  lyricTheme.value = id;
  localStorage.setItem(KEY, id);
}

export const ORBIT_ANCHORS = [
  { id: 'tree', name: '圣诞树' },
  { id: 'beam', name: '竖向光柱' },
] as const;
export type OrbitAnchor = (typeof ORBIT_ANCHORS)[number]['id'];

const ORBIT_ANCHOR_KEY = 'modo.orbitAnchor';
export const orbitAnchor = ref<OrbitAnchor>(
  ORBIT_ANCHORS.find(item => item.id === localStorage.getItem(ORBIT_ANCHOR_KEY))?.id ?? 'tree',
);

export function setOrbitAnchor(id: OrbitAnchor): void {
  orbitAnchor.value = id;
  localStorage.setItem(ORBIT_ANCHOR_KEY, id);
}
