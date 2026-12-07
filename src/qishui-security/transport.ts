import type { NativeResponse } from './types';
// Transport adapter for the isolated Passport security runtime.
export function installTransport(): void {
  let serial = 0;
  const pending = new Map<number, { resolve: (value: NativeResponse) => void; reject: (error: Error) => void; timer: number }>();
  window.modoHost = (method: string, args: unknown) => new Promise<NativeResponse>((resolve, reject) => {
    const id = ++serial;
    const timer = window.setTimeout(() => { pending.delete(id); reject(new Error('汽水请求超时')); }, 45000);
    pending.set(id, { resolve, reject, timer });
    parent.postMessage({ source: 'modo-qishui', id, method, args }, location.origin);
  });
  addEventListener('message', event => {
    if (event.source !== parent || event.origin !== location.origin || event.data?.source !== 'modo-qishui-reply') return;
    const job = pending.get(event.data.id);
    if (!job) return;
    pending.delete(event.data.id); clearTimeout(job.timer);
    if (event.data.error) job.reject(new Error(event.data.error)); else job.resolve(event.data.value);
  });
  let token = localStorage.getItem('xmst') || '';
  if (!/^[A-Za-z0-9_-]{118}==$/.test(token || '')) {
    const bytes = crypto.getRandomValues(new Uint8Array(88));
    token = btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_') + '==';
    // 88 bytes have two padding characters already.
    token = token.replace(/=+$/, '') + '==';
  }
  localStorage.setItem('xmst', token); localStorage.setItem('xmsty', token);
  const proto = XMLHttpRequest.prototype;
  const open = proto.open, send = proto.send, header = proto.setRequestHeader;
  proto.open = function(this: XMLHttpRequest, method: string, url: string | URL, async: boolean = true) {
    this.modoRequest = { method, url: new URL(String(url), location.href).href, headers: {} };
    return open.call(this, method, url, async);
  };
  proto.setRequestHeader = function(this: XMLHttpRequest, name: string, value: string) {
    if (this.modoRequest) this.modoRequest.headers[name] = value;
    // Passport headers, including User-Agent, are sent by the native transport.
    if (this.modoRequest?.url.startsWith('https://api.qishui.com/passport/')) return;
    return header.call(this, name, value);
  };
  proto.send = function(this: XMLHttpRequest, body?: Document | XMLHttpRequestBodyInit | null) {
    const request = this.modoRequest;
    if (!request || !request.url.startsWith('https://api.qishui.com/passport/')) return send.call(this, body);
    const xhr = this;
    const signed = new URL(request.url);
    const passportQr = ['/passport/web/get_qrcode/', '/passport/web/check_qrconnect/'].includes(signed.pathname);
    if (passportQr && ((signed.searchParams.get('a_bogus') || '').length !== 44 || signed.searchParams.get('msToken') !== localStorage.getItem('xmst'))) {
      xhr.modoError = '汽水签名或令牌不匹配，已停止发送请求';
      queueMicrotask(() => xhr.dispatchEvent(new ProgressEvent('error')));
      return;
    }
    window.modoHost('request', { ...request, userAgent: navigator.userAgent, body: body == null ? null : String(body) }).then(result => {
      for (const [key, value] of Object.entries({ status: result.status, responseText: result.body, response: result.body, responseURL: request.url, readyState: 4 })) {
        Object.defineProperty(xhr, key, { configurable: true, value });
      }
      xhr.getAllResponseHeaders = () => '';
      xhr.dispatchEvent(new Event('readystatechange'));
      xhr.dispatchEvent(new ProgressEvent('load'));
      xhr.dispatchEvent(new ProgressEvent('loadend'));
    }).catch(error => {
      xhr.modoError = error.message;
      xhr.dispatchEvent(new ProgressEvent('error'));
      xhr.dispatchEvent(new ProgressEvent('loadend'));
    });
  };
}
