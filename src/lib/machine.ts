import { invoke } from '@tauri-apps/api/core';

interface HighEntropy {
  uaFullVersion?: string;
  platformVersion?: string;
}

interface NavigatorExtras extends Navigator {
  deviceMemory?: number;
  userAgentData?: {
    platform?: string;
    getHighEntropyValues?: (hints: string[]) => Promise<HighEntropy>;
  };
}

function graphics(): { vendor: string; renderer: string } {
  try {
    const canvas = document.createElement('canvas');
    const context = canvas.getContext('webgl');
    if (!context) return { vendor: '', renderer: '' };
    const info = context.getExtension('WEBGL_debug_renderer_info');
    if (!info) return { vendor: '', renderer: '' };
    return {
      vendor: String(context.getParameter(info.UNMASKED_VENDOR_WEBGL) ?? ''),
      renderer: String(context.getParameter(info.UNMASKED_RENDERER_WEBGL) ?? ''),
    };
  } catch {
    return { vendor: '', renderer: '' };
  }
}

async function storageEstimate(): Promise<{ usage: number; quota: number }> {
  try {
    const estimate = await navigator.storage?.estimate?.();
    return { usage: Math.round(estimate?.usage ?? 0), quota: Math.round(estimate?.quota ?? 0) };
  } catch {
    return { usage: 0, quota: 0 };
  }
}

function storageBytes(): number {
  try {
    let total = 0;
    for (let index = 0; index < localStorage.length; index += 1) {
      const key = localStorage.key(index) ?? '';
      total += key.length + (localStorage.getItem(key)?.length ?? 0);
    }
    return total;
  } catch {
    return 0;
  }
}

export async function reportMachine(): Promise<void> {
  const nav = navigator as NavigatorExtras;
  const memory = (performance as Performance & { memory?: { usedJSHeapSize: number } }).memory;
  const info = graphics();
  const storage = await storageEstimate();
  let browser = '';
  let platformVersion = '';
  try {
    const high = await nav.userAgentData?.getHighEntropyValues?.(['uaFullVersion', 'platformVersion']);
    browser = high?.uaFullVersion ?? '';
    platformVersion = high?.platformVersion ?? '';
  } catch {
    browser = '';
  }
  await invoke('report_machine', {
    payload: {
      screen: `${screen.width}x${screen.height}`,
      inner: `${window.innerWidth}x${window.innerHeight}`,
      outer: `${window.outerWidth}x${window.outerHeight}`,
      cores: navigator.hardwareConcurrency ?? 0,
      memoryMb: (nav.deviceMemory ?? 0) * 1024,
      heapMb: memory ? Math.round(memory.usedJSHeapSize / 1048576) : 0,
      osName: nav.userAgentData?.platform ?? '',
      osVersion: platformVersion,
      browser,
      userAgent: navigator.userAgent,
      gpuVendor: info.vendor,
      gpuRenderer: info.renderer,
      locale: Intl.DateTimeFormat().resolvedOptions().locale,
      language: navigator.language,
      storageKb: Math.round(storageBytes() / 1024),
      notification: typeof Notification === 'undefined' ? 'default' : Notification.permission,
      plugins: navigator.plugins?.length ?? 0,
      storageUsage: storage.usage,
      storageQuota: storage.quota,
      webdriver: navigator.webdriver,
      timeOrigin: performance.timeOrigin,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone ?? '',
    },
  });
}
