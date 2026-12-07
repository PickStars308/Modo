import { ref, watch } from 'vue';
import { isTauri, isWindows } from './platform';
import type { BackgroundTransition, FlowLyricStyle } from './lyricTheme';

export const desktopWallpaperSupported = isTauri && isWindows;
export const desktopWallpaperEnabled = ref(desktopWallpaperSupported && localStorage.getItem('modo.desktopWallpaper') === '1');
export const wallpaperChannelName = 'modo-desktop-wallpaper';

export interface WallpaperContent {
  trackDuration?: number;
  theme: string;
  flowStyle: FlowLyricStyle;
  lines: { time: number; text: string }[];
  title: string;
  artist: string;
  cover: string;
  color: string;
  glowColor: string;
  glowPerCharacter: boolean;
  backgroundRevision: number | null;
  backgroundInterval: number;
  backgroundRandomTransition: boolean;
  backgroundTransition: BackgroundTransition;
  backgroundImage: number | null;
  video: boolean;
}

export type WallpaperMessage =
  | { type: 'ready' }
  | { type: 'content'; content: WallpaperContent }
  | { type: 'playback'; time: number; rate: number; playing: boolean; bins: Uint8Array<ArrayBuffer>; sampleRate: number };

watch(desktopWallpaperEnabled, (enabled) => {
  localStorage.setItem('modo.desktopWallpaper', enabled ? '1' : '0');
});
