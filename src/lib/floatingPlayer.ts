import { invoke } from '@tauri-apps/api/core';

export const floatingChannelName = 'modo-floating-player';

export interface FloatingState {
  title: string;
  artist: string;
  cover: string;
  playing: boolean;
  progress: number;
  duration: number;
  lyric: string;
  nextLyric: string;
  queueTracks: Array<{ key: string; title: string; artist: string }>;
  liked: boolean;
  mode: string;
  queueIndex?: number;
}

export type FloatingIncoming = { type: 'state'; state: FloatingState };

export type FloatingOutgoing =
  | { type: 'ready' }
  | {
      type: 'command';
      action: 'toggle' | 'next' | 'prev' | 'seek' | 'like' | 'mode' | 'close' | 'play-index';
      ratio?: number;
      index?: number;
    };

// Outer window dimensions in logical pixels, including the transparent inset.
export const FLOATING_COLLAPSED = { width: 282, height: 62 };
export const FLOATING_EXPANDED = { width: 378, height: 173 };
export const FLOATING_QUEUE_HEIGHT = 168;

export async function openFloatingPlayer(): Promise<void> {
  await invoke('open_floating_player');
}

export async function closeFloatingPlayer(): Promise<void> {
  await invoke('close_floating_player');
}

export async function resizeFloatingPlayerRaw(width: number, height: number): Promise<void> {
  await invoke('resize_floating_player', { width, height });
}

