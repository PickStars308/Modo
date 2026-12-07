const blockMultiTouch = (event: Event): void => {
  if ('touches' in event && (event as TouchEvent).touches.length > 1) event.preventDefault();
};
document.addEventListener('gesturestart', (event) => event.preventDefault());
document.addEventListener('gesturechange', (event) => event.preventDefault());
document.addEventListener('touchmove', blockMultiTouch, { passive: false });
document.addEventListener('wheel', (event) => { if (event.ctrlKey) event.preventDefault(); }, { passive: false });

import { createApp } from 'vue';
import 'virtual:uno.css';
import './lib/liquidGlass.css';
import App from './App.vue';
import { cachedSession } from './lib/api';
import { startSigner } from './lib/bdms';
import { reportMachine } from './lib/machine';
import { isAndroid, isMobile, isTauri } from './lib/platform';
import { applyAccent, getAccent } from './lib/theme';
import { router } from './router';

document.documentElement.classList.toggle('is-mobile', isMobile);
document.documentElement.classList.toggle('is-android', isAndroid);
document.documentElement.classList.toggle('is-browser', !isTauri);
applyAccent(getAccent());

// Auxiliary windows identify themselves through the globals their Rust side injects
// with an initialization script; the `window` query parameter is honoured too so a
// plain browser tab can open either view directly.
const windowKind = new URLSearchParams(location.search).get('window');
const floatingWindow = windowKind === 'floating'
  || Boolean((window as Window & { __MODO_FLOATING_PLAYER__?: boolean }).__MODO_FLOATING_PLAYER__);
const wallpaperWindow = windowKind === 'wallpaper'
  || Boolean((window as Window & { __MODO_WALLPAPER__?: boolean }).__MODO_WALLPAPER__);

if (floatingWindow) {
  const { default: FloatingPlayerView } = await import('./views/FloatingPlayerView.vue');
  createApp(FloatingPlayerView).mount('#app');
} else if (wallpaperWindow) {
  const { default: DesktopWallpaperView } = await import('./views/DesktopWallpaperView.vue');
  createApp(DesktopWallpaperView).mount('#app');
} else {
  if (isTauri) {
    await reportMachine().catch(() => { });
    await startSigner().catch(() => { });
  }
  await cachedSession();
  await router.replace('/');

  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    const target = event.target as HTMLElement | null;
    const button = target?.closest('[role="button"]') as HTMLElement | null;
    if (!button) return;
    event.preventDefault();
    button.click();
  });

  createApp(App).use(router).mount('#app');
}
