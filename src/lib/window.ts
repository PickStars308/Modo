import { isTauri } from './platform';

export type ResizeDirection =
  | 'North'
  | 'South'
  | 'East'
  | 'West'
  | 'NorthEast'
  | 'NorthWest'
  | 'SouthEast'
  | 'SouthWest';

type AppWindow = import('@tauri-apps/api/window').Window;

async function currentWindow(): Promise<AppWindow | null> {
  if (!isTauri) return null;
  const { getCurrentWindow } = await import('@tauri-apps/api/window');
  return getCurrentWindow();
}

export async function minimizeWindow(): Promise<void> {
  (await currentWindow())?.minimize();
}

export async function toggleMaximizeWindow(): Promise<void> {
  (await currentWindow())?.toggleMaximize();
}

export async function closeWindow(): Promise<void> {
  (await currentWindow())?.close();
}

/**
 * Toggles native fullscreen (covers the Windows taskbar) and reports the new state.
 *
 * Tauri computes the fullscreen rect from the window's own monitor, so the Wails-era
 * geometry correction (rotated panels ended up with a swapped size) and the
 * "resize while maximised nudges the window" workaround are both unnecessary here.
 * The maximised state is still restored explicitly: toggling maximise inside a
 * fullscreen window leaves the OS zoom flag behind, which shows up as square corners
 * and unresponsive caption buttons once fullscreen is left.
 */
export async function toggleFullscreenWindow(): Promise<boolean> {
  const win = await currentWindow();
  if (!win) return false;
  const entering = !(await win.isFullscreen());
  const wasMaximised = entering ? await win.isMaximized() : false;
  await win.setFullscreen(entering);
  if (!entering) {
    try {
      const isMaximised = await win.isMaximized();
      if (wasMaximised && !isMaximised) await win.maximize();
      else if (!wasMaximised && isMaximised) await win.unmaximize();
    } catch {
      // Best effort: the window is already out of fullscreen here.
    }
  }
  return entering;
}

export async function isWindowFullscreen(): Promise<boolean> {
  return (await currentWindow())?.isFullscreen() ?? false;
}
export async function isWindowMaximized(): Promise<boolean> {
  return (await currentWindow())?.isMaximized() ?? false;
}

export async function startDragging(): Promise<void> {
  (await currentWindow())?.startDragging();
}

export async function startResize(direction: ResizeDirection): Promise<void> {
  (await currentWindow())?.startResizeDragging(direction);
}

export async function onWindowResized(callback: () => void): Promise<() => void> {
  const win = await currentWindow();
  if (!win) return () => {};
  return win.onResized(callback);
}
