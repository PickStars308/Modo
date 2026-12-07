import { reactive, ref } from 'vue';

export type ShortcutAction = 'volumeUp' | 'volumeDown' | 'prev' | 'next' | 'toggle' | 'refresh';

export interface ShortcutItem {
  action: ShortcutAction;
  label: string;
}

export const SHORTCUT_ITEMS: ShortcutItem[] = [
  { action: 'volumeUp', label: '增大音量' },
  { action: 'volumeDown', label: '减小音量' },
  { action: 'prev', label: '上一曲' },
  { action: 'next', label: '下一曲' },
  { action: 'toggle', label: '播放 / 暂停' },
  { action: 'refresh', label: '刷新同步' },
];

const DEFAULTS: Record<ShortcutAction, string> = {
  volumeUp: 'Ctrl+ArrowUp',
  volumeDown: 'Ctrl+ArrowDown',
  prev: 'Ctrl+ArrowLeft',
  next: 'Ctrl+ArrowRight',
  toggle: 'Space',
  refresh: 'F5',
};

const KEY = 'modo.shortcuts';

function load(): Record<ShortcutAction, string> {
  const result = { ...DEFAULTS };
  try {
    const parsed = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Record<ShortcutAction, string>>;
    for (const item of SHORTCUT_ITEMS) {
      const value = parsed[item.action];
      if (typeof value === 'string' && value) result[item.action] = value;
    }
  } catch {
    return result;
  }
  return result;
}

export const shortcuts = reactive<Record<ShortcutAction, string>>(load());

export const recordingShortcut = ref(false);

export function setShortcut(action: ShortcutAction, combo: string): void {
  shortcuts[action] = combo;
  localStorage.setItem(KEY, JSON.stringify(shortcuts));
}

export function resetShortcut(action: ShortcutAction): void {
  shortcuts[action] = DEFAULTS[action];
  localStorage.setItem(KEY, JSON.stringify(shortcuts));
}

export function resetShortcuts(): void {
  for (const item of SHORTCUT_ITEMS) shortcuts[item.action] = DEFAULTS[item.action];
  localStorage.setItem(KEY, JSON.stringify(shortcuts));
}

export function comboFromEvent(event: KeyboardEvent): string | null {
  if (['Control', 'Shift', 'Alt', 'Meta'].includes(event.key)) return null;
  const parts: string[] = [];
  if (event.ctrlKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  if (event.shiftKey) parts.push('Shift');
  if (event.metaKey) parts.push('Meta');
  let key = event.key;
  if (key === ' ') key = 'Space';
  else if (key.length === 1) key = key.toUpperCase();
  parts.push(key);
  return parts.join('+');
}
