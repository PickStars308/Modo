import { invoke } from '@tauri-apps/api/core';

let frame: HTMLIFrameElement | undefined;
let ready: Promise<void> | undefined;
let verificationDialog: HTMLDialogElement | undefined;
let nextId = 0;
const pending = new Map<number, { resolve: (value: unknown) => void; reject: (error: Error) => void; timer: number }>();

function initialize(): Promise<void> {
  if (ready) return ready;
  ready = new Promise((resolve, reject) => {
    frame = document.createElement('iframe');
    frame.title = '汽水音乐安全验证';
    verificationDialog = document.createElement('dialog');
    verificationDialog.setAttribute('aria-label', '汽水音乐安全验证');
    verificationDialog.style.cssText = 'padding:0;border:0;width:90vw;height:90vh;max-width:980px;border-radius:16px;visibility:hidden';
    verificationDialog.addEventListener('cancel', event => { event.preventDefault(); cancelQishuiLogin(); });
    frame.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;border:0;visibility:hidden;pointer-events:none';
    const timeout = window.setTimeout(() => { ready = undefined; reject(new Error('汽水安全页面加载超时')); }, 25000);
    const listener = async (event: MessageEvent) => {
      if (event.source !== frame?.contentWindow || event.origin !== location.origin) return;
      const message = event.data;
      if (message?.source === 'modo-qishui-start-error') { clearTimeout(timeout); reject(new Error(message.error)); return; }
      if (message?.source === 'modo-qishui-ready') { clearTimeout(timeout); resolve(); return; }
      if (message?.source === 'modo-qishui-result') {
        const job = pending.get(message.id);
        if (!job) return;
        pending.delete(message.id); clearTimeout(job.timer);
        if (message.error) job.reject(new Error(message.error)); else job.resolve(message.value);
        return;
      }
      if (message?.source !== 'modo-qishui') return;
      try {
        let value: unknown;
        if (message.method === 'verification') {
          const visible = Boolean(message.args.visible);
          if (verificationDialog) {
            if (verificationDialog.open) verificationDialog.close();
            verificationDialog.style.visibility = visible ? 'visible' : 'hidden';
            if (visible) verificationDialog.showModal();
          }
          frame!.style.visibility = visible ? 'visible' : 'hidden';
          frame!.style.pointerEvents = visible ? 'auto' : 'none';
          value = true;
        } else if (message.method === 'identity') value = await invoke('qishui_auth_identity');
        else if (message.method === 'request') value = await invoke('qishui_auth_request', { request: message.args });
        else if (message.method === 'complete') value = await invoke('qishui_auth_complete', { data: message.args.data });
        else throw new Error('未知汽水安全请求');
        frame?.contentWindow?.postMessage({ source: 'modo-qishui-reply', id: message.id, value }, location.origin);
      } catch (error) {
        frame?.contentWindow?.postMessage({ source: 'modo-qishui-reply', id: message.id, error: String(error) }, location.origin);
      }
    };
    window.addEventListener('message', listener);
    frame.src = import.meta.env.BASE_URL + 'qishui-auth.html';
    verificationDialog.appendChild(frame);
    document.body.appendChild(verificationDialog);
    verificationDialog.show();
  });
  return ready;
}

export async function qishuiAuthCall<T>(method: 'qr' | 'check' | 'cancel'): Promise<T> {
  await initialize();
  return new Promise((resolve, reject) => {
    const id = ++nextId;
    const timer = window.setTimeout(() => { pending.delete(id); reject(new Error('汽水登录超时，请重新连接')); }, method === 'check' ? 180000 : 60000);
    pending.set(id, { resolve: value => resolve(value as T), reject, timer });
    frame!.contentWindow!.postMessage({ source: 'modo-qishui-call', id, method }, location.origin);
  });
}

export function cancelQishuiLogin(): void {
  if (!frame) return;
  verificationDialog?.close();
  frame.style.visibility = 'hidden';
  frame.style.pointerEvents = 'none';
  void qishuiAuthCall('cancel').catch(() => { });
}
