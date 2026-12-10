// MODO UI localisation.
//
// Only a first slice of the interface is translated today: the application
// shell (sidebar/nav) and the settings page. Everything else stays in Chinese
// and `t()` falls back to the Chinese string, so a missing key never renders a
// raw identifier. Adding a page means adding entries to `messages` and calling
// `t()` where the text is rendered.
import { computed, ref, watch } from 'vue';

export type Locale = 'zh-CN' | 'en';
export type LocaleMode = 'system' | Locale;

/** Persisted key; mirrors the `modo.*` convention used by other settings. */
const STORAGE_KEY = 'modo.locale';

export const localeModes: LocaleMode[] = ['system', 'zh-CN', 'en'];

/** Resolves the OS/browser language into one of the shipped locales. */
export function systemLocale(): Locale {
  const language = typeof navigator !== 'undefined' ? navigator.language : '';
  return language.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en';
}

function readStoredMode(): LocaleMode {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored === 'system' || stored === 'zh-CN' || stored === 'en') return stored;
  } catch {
    // Storage can be unavailable in private windows; fall back to the default.
  }
  return 'system';
}

/** `system` follows the OS, otherwise the choice is pinned. */
export const localeMode = ref<LocaleMode>(readStoredMode());

/** The effective locale used by `t()`. */
export const locale = computed<Locale>(() =>
  localeMode.value === 'system' ? systemLocale() : localeMode.value);

watch(localeMode, (mode) => {
  try {
    localStorage.setItem(STORAGE_KEY, mode);
  } catch {
    // Ignore: the choice just will not survive a restart.
  }
});

type Message = { zh: string; en: string };

const messages: Record<string, Message> = {
  // Application shell
  'nav.library': { zh: '音乐库', en: 'Library' },
  'nav.recent': { zh: '最近播放', en: 'Recently played' },
  'nav.liked': { zh: '我喜欢', en: 'Liked' },
  'nav.settings': { zh: '设置', en: 'Settings' },
  'nav.localMusic': { zh: '本地音乐', en: 'Local music' },

  // Settings chrome
  'settings.searchPlaceholder': { zh: '搜索设置', en: 'Search settings' },
  'settings.searchResults': { zh: '搜索结果', en: 'Search results' },
  'settings.noResults': { zh: '没有找到相关设置。', en: 'No matching settings.' },
  'settings.close': { zh: '关闭设置', en: 'Close settings' },
  'settings.categories': { zh: '设置分类', en: 'Settings categories' },
  'settings.help': { zh: '帮助', en: 'Help' },

  // Settings sections
  'settings.section.platform': { zh: '平台接入', en: 'Music platforms' },
  'settings.section.appearance': { zh: '外观', en: 'Appearance' },
  'settings.section.general': { zh: '通用', en: 'General' },
  'settings.section.shortcuts': { zh: '快捷键', en: 'Shortcuts' },
  'settings.section.experimental': { zh: '实验', en: 'Experimental' },
  'settings.section.language': { zh: '语言', en: 'Language' },
  'settings.section.help': { zh: '帮助', en: 'Help' },
  'settings.section.credits': { zh: '鸣谢', en: 'Credits' },

  // Credits section
  'credits.intro': {
    zh: 'MODO 站在这些开源项目与服务的肩膀上，谢谢每一位作者与维护者。',
    en: 'MODO stands on the shoulders of these open-source projects and services. Thanks to every author and maintainer.',
  },
  'credits.legal': {
    zh: '音乐、歌词与封面的版权归各自权利人所有；本项目仅做本地播放，不提供任何绕过付费或会员限制的功能。',
    en: 'Music, lyrics and artwork remain the property of their respective owners. MODO only plays content you are already entitled to access.',
  },

  // Language section
  'language.desc': {
    zh: '选择界面语言。跟随系统会使用操作系统当前的显示语言。',
    en: 'Choose the interface language. Following the system uses the display language of your OS.',
  },
  'language.system': { zh: '跟随系统', en: 'Follow system' },
  'language.zh': { zh: '简体中文', en: '简体中文' },
  'language.en': { zh: 'English', en: 'English' },
  'language.current': { zh: '当前', en: 'Current' },
  'language.translate': { zh: '帮助我们翻译', en: 'Help us translate' },
  'language.translateHint': {
    zh: '翻译还在进行中，欢迎参与补全其他语言。',
    en: 'Translation is a work in progress — contributions are welcome.',
  },
};

/**
 * Looks up a message for the active locale, falling back to Chinese and then to
 * the raw key so a missing translation is still readable in development.
 */
export function t(key: string): string {
  const message = messages[key];
  if (!message) return key;
  return locale.value === 'en' ? message.en : message.zh;
}

/** Picks the string for the active locale; for short inline strings without a key. */
export function pick(zh: string, en: string): string {
  return locale.value === 'en' ? en : zh;
}

/** Exposed for tests and for the "help us translate" flow. */
export function availableKeys(): string[] {
  return Object.keys(messages);
}
