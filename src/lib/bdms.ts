import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

const BDMS_VERSION = '1.0.0.41';
const GLUE_VERSION = '1.0.0.36';
const GLUE_SOURCES = [
  `https://lf-headquarters-speed.yhgfb-cn-static.com/obj/rc-client-security/web/glue/${GLUE_VERSION}/sdk-glue.js`,
  `https://lf-c-flwb.bytetos.com/obj/rc-client-security/web/glue/${GLUE_VERSION}/sdk-glue.js`,
];
async function inject(target: Window, source: string): Promise<boolean> {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (value: boolean) => {
      if (settled) return;
      settled = true;
      resolve(value);
    };
    try {
      const script = target.document.createElement('script');
      script.src = source;
      script.async = true;
      script.onload = () => finish(true);
      script.onerror = () => finish(false);
      target.document.head.appendChild(script);
    } catch {
      finish(false);
      return;
    }
    window.setTimeout(() => finish(false), 8000);
  });
}
const AID = '386088';
const PAGE_ID = 24554;
const PATHS = ['/passport'];
const REACT_SOURCES = ['/bdms/react.js', '/bdms/react-dom.js'];
const CORE_SOURCES = ['/bdms/bdms.js', '/bdms/sdk-glue.js'];

interface SigningFrame {
  frame: HTMLIFrameElement;
  window: Window & typeof globalThis;
  captured: string[];
}

let booting: Promise<SigningFrame | null> | null = null;

function injectCapture(target: Window): string[] {
  const captured: string[] = [];
  const scope = target as unknown as Record<string, unknown>;
  class Recorder {
    private url = '';
    open(_method: string, url: string): void {
      this.url = url;
    }
    setRequestHeader(): void {}
    send(): void {
      captured.push(this.url);
    }
    abort(): void {}
    addEventListener(): void {}
    removeEventListener(): void {}
    getAllResponseHeaders(): string {
      return '';
    }
  }
  scope.XMLHttpRequest = Recorder;
  scope.fetch = ((input: unknown) => {
    captured.push(String(input));
    return Promise.resolve(new Response('{}', { status: 200, headers: { 'content-type': 'application/json' } }));
  }) as typeof fetch;
  const nav = target.navigator as Navigator & { sendBeacon?: (url: string) => boolean };
  nav.sendBeacon = () => true;
  scope.Image = class {
    set src(_value: string) {}
  };
  return captured;
}

async function boot(): Promise<SigningFrame | null> {
  const frame = document.createElement('iframe');
  frame.setAttribute('aria-hidden', 'true');
  frame.style.cssText = 'position:fixed;width:0;height:0;border:0;opacity:0;pointer-events:none';
  document.body.appendChild(frame);
  const target = frame.contentWindow;
  if (!target) {
    frame.remove();
    return null;
  }
  const captured = injectCapture(target);
  const scope = target as unknown as Record<string, unknown>;
  const react = [];
  for (const source of REACT_SOURCES) react.push(await inject(target, source));
  if (react.every(Boolean)) {
    scope.ucSecondVerifyReact = scope.React;
    scope.ucSecondVerifyReactDom = scope.ReactDOM;
  }
  const core = [];
  for (const source of CORE_SOURCES) core.push(await inject(target, source));
  const local = core.every(Boolean);
  if (local && typeof scope.bdms !== 'undefined' && typeof scope._SdkGlueInit === 'function') {
    // 本地文件齐全，bdms 已就位，glue 的 isLoaded() 会直接放行，不会再去 CDN 取
  } else {
    let remote = false;
    for (const source of GLUE_SOURCES) {
      if (await inject(target, source)) {
        remote = true;
        break;
      }
    }
    if (!remote || typeof scope._SdkGlueInit !== 'function') {
      frame.remove();
      return null;
    }
  }
  const init = scope._SdkGlueInit as (options: unknown) => unknown;
  const options = {
    self: { aid: AID, pageId: PAGE_ID },
    bdms: { aid: AID, paths: PATHS },
  };
  try {
    const result = init(options) as Promise<unknown> | undefined;
    if (result && typeof result.then === 'function') await result.catch(() => { });
  } catch {
    frame.remove();
    return null;
  }
  const versions = scope._sdkGlueVersionMap as { bdmsVersion?: string } | undefined;
  if (versions?.bdmsVersion && versions.bdmsVersion !== BDMS_VERSION) {
    frame.remove();
    return null;
  }
  await new Promise((resolve) => window.setTimeout(resolve, 400));
  return { frame, window: target as Window & typeof globalThis, captured };
}

export async function signUrl(url: string): Promise<string> {
  const session = await (booting ??= boot());
  if (!session) return url;
  session.captured.length = 0;
  try {
    const scope = session.window as unknown as { XMLHttpRequest: new () => { open: (m: string, u: string) => void; send: () => void } };
    const probe = new scope.XMLHttpRequest();
    probe.open('GET', url);
    probe.send();
  } catch {
    return url;
  }
  for (let attempt = 0; attempt < 60; attempt += 1) {
    if (session.captured.length > 0) break;
    await new Promise((resolve) => window.setTimeout(resolve, 10));
  }
  return session.captured[0] ?? url;
}

export async function signBogus(url: string): Promise<string> {
  const signed = await signUrl(url);
  try {
    return new URL(signed).searchParams.get('a_bogus') ?? '';
  } catch {
    return '';
  }
}

export function disposeSigner(): void {
  booting = null;
}

export async function startSigner(): Promise<void> {
  await listen<{ id: number; url: string }>('modo:sign-request', async (event) => {
    let value = '';
    try {
      value = await signBogus(event.payload.url);
    } catch {
      value = '';
    }
    await invoke('submit_signature', { id: event.payload.id, value });
  });
}

if (import.meta.env.DEV) {
  (window as Window & { __modoSign?: unknown }).__modoSign = signBogus;
}
