
const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;

export const isMobile = /Android|iPhone|iPad|iPod|Mobile/i.test(ua);

export const isAndroid = /Android/i.test(ua);

export const isWindows = /Windows/i.test(ua);

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
