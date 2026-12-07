import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isMobile } from './platform';
import { shortcuts } from './shortcuts';

export async function syncGlobalShortcuts(): Promise<string[]> {
  if (isMobile) return [];
  const bindings = Object.entries(shortcuts)
    .filter(([action, accelerator]) => action !== 'refresh' && /(Ctrl|Alt|Shift|Meta|Super)\+/.test(accelerator))
    .map(([action, accelerator]) => ({ action, accelerator }));
  try {
    return await invoke<string[]>('set_global_shortcuts', { bindings });
  } catch {
    return [];
  }
}

export async function listenGlobalShortcut(
  handler: (action: string) => void,
): Promise<UnlistenFn> {
  if (isMobile) return () => {};
  return listen<string>('modo-global-shortcut', (event) => handler(event.payload));
}
