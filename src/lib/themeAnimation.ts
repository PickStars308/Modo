import { onBeforeUnmount, onMounted } from 'vue';
import { isMobile } from './platform';

/** Starts a theme animation only while its theme surface is visible and the document is active. */
export function useThemeAnimation(run: () => void, stop: () => void = () => {}): void {
  let observer: IntersectionObserver | undefined;
  let active = false;

  const sync = () => {
    if (!document.hidden && (!observer || active)) run();
    else stop();
  };

  onMounted(() => {
    const root = document.querySelector<HTMLElement>('.theme-background-surface');
    if ('IntersectionObserver' in window && root) {
      observer = new IntersectionObserver(([entry]) => { active = entry.isIntersecting; sync(); });
      observer.observe(root);
    } else active = true;
    document.addEventListener('visibilitychange', sync);
    sync();
  });

  onBeforeUnmount(() => {
    document.removeEventListener('visibilitychange', sync);
    observer?.disconnect();
    stop();
  });
}

/**
 * Cheap heuristic for phones and laptops that cannot afford a full-screen canvas at 60fps.
 * Every value here is present in Android WebView; the defaults assume a capable device so a
 * missing field never degrades the picture by itself.
 */
export function isLowPowerDevice(): boolean {
  const cores = navigator.hardwareConcurrency || 8;
  const memory = (navigator as Navigator & { deviceMemory?: number }).deviceMemory ?? 8;
  return cores <= 4 || memory <= 4;
}

/** Frames per second a theme may spend while it is actually on screen. */
export function themeFrameBudget(): number {
  // Desktops keep the full rate; only weak phones trade smoothness for battery.
  return isMobile && isLowPowerDevice() ? 30 : 60;
}

/** Limit canvas backing pixels on mobile, especially high-DPR devices. */
export function themePixelRatio(width: number, height: number, mobile = false): number {
  const budget = mobile ? 480_000 : 1_400_000;
  return Math.min(mobile ? 1 : 1.35, window.devicePixelRatio || 1,
    Math.sqrt(budget / Math.max(1, width * height)));
}

export interface ThemeLoopOptions {
  /** Frames per second while the lyric scene is on screen. Defaults to the device budget. */
  fps?: number;
  /** Frames per second while the theme only paints the app backdrop. Defaults to 30. */
  backgroundFps?: number;
  /** Read the component's own idle condition (paused animation, reduced motion, ...). */
  idle?: () => boolean;
  /** True while the scene is only the app backdrop, so the loop can spend less time on it. */
  isBackground?: () => boolean;
}

export interface ThemeLoop {
  start(): void;
  stop(): void;
  /** Restart the loop after props that gate it changed. */
  sync(): void;
}

/**
 * One rAF chain per theme with a frame budget.
 *
 * Themes animate soft, slow ambient motion (drifting particles, rain, glow), so dropping the
 * backdrop to 30fps — and the whole loop while the window is hidden — is invisible but removes
 * the constant full-screen redraw that heats phones up. The callback must draw exactly one
 * frame and return; the loop owns the scheduling.
 */
export function useThemeLoop(step: (now: number) => void, options: ThemeLoopOptions = {}): ThemeLoop {
  const fps = options.fps ?? themeFrameBudget();
  const backgroundFps = Math.min(options.backgroundFps ?? 30, fps);
  let handle = 0;
  let lastFrame = 0;

  const stop = () => {
    if (handle) cancelAnimationFrame(handle);
    handle = 0;
    lastFrame = 0;
  };

  const tick = (now: number) => {
    handle = 0;
    const target = options.isBackground?.() ? backgroundFps : fps;
    // `-1` absorbs the sub-millisecond jitter of vsync timestamps.
    if (lastFrame && now - lastFrame < 1000 / target - 1) {
      handle = requestAnimationFrame(tick);
      return;
    }
    lastFrame = now;
    step(now);
    handle = requestAnimationFrame(tick);
  };

  const start = () => {
    if (handle || document.hidden || options.idle?.()) return;
    lastFrame = 0;
    handle = requestAnimationFrame(tick);
  };

  const sync = () => {
    stop();
    start();
  };

  onMounted(() => {
    document.addEventListener('visibilitychange', sync);
    start();
  });

  onBeforeUnmount(() => {
    document.removeEventListener('visibilitychange', sync);
    stop();
  });

  return { start, stop, sync };
}
