
const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;

export const isMobile = /Android|iPhone|iPad|iPod|Mobile/i.test(ua);

export const isAndroid = /Android/i.test(ua);

export const isWindows = /Windows/i.test(ua);

// Tauri 2 injects `__TAURI_INTERNALS__` before any app code runs; a plain browser
// tab does not have it, which is how the browser fallbacks are selected.
export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
