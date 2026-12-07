import bdmsResource from '../assets/qishui-security/bdms.js?url';
import glueResource from '../assets/qishui-security/sdk-glue.js?url';
import reactResource from '../assets/qishui-security/react.js?url';
import reactDomResource from '../assets/qishui-security/react-dom.js?url';
import { installTransport } from './transport';
import { installLoginFlow } from './login';
import type { Decision, PassportRequest } from './types';

async function loadScript(path: string): Promise<void> {
  await new Promise<void>((resolve, reject) => {
    const script = document.createElement('script');
    script.src = path;
    script.onload = () => resolve();
    script.onerror = () => reject(new Error('汽水验证资源加载失败：' + new URL(path, location.href).pathname));
    document.head.appendChild(script);
  });
}

window.__qishuiBrowserInfo = async () => {
  const estimate = await navigator.storage?.estimate().catch(() => undefined);
  let storageSize = 0;
  for (let index = 0; index < localStorage.length; index++) storageSize += (localStorage.getItem(localStorage.key(index) || '') || '').length;
  let gpu: { vendor?: string; renderer?: string } = {};
  const gl = document.createElement('canvas').getContext('webgl');
  if (gl) {
    const debug = gl.getExtension('WEBGL_debug_renderer_info');
    if (debug) gpu = { vendor: gl.getParameter(debug.UNMASKED_VENDOR_WEBGL), renderer: gl.getParameter(debug.UNMASKED_RENDERER_WEBGL) };
    gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
  let permissions: { name: string; state: PermissionState }[] = [];
  try { permissions = [{ name: 'notifications', state: (await navigator.permissions.query({ name: 'notifications' })).state }]; } catch { /* Optional WebView permission API. */ }
  const environment = {
    hardwareConcurrency: navigator.hardwareConcurrency,
    webdriver: navigator.webdriver,
    plugins: navigator.plugins.length,
    chromedriver: false, shelldriver: false,
    permissions, webgl: gpu,
    stoargeStatus: {
      indexedDB: { idb: typeof indexedDB, open: typeof indexedDB.open, indexedDB: typeof indexedDB,
        IDBKeyRange: typeof IDBKeyRange, openDatabase: typeof (window as unknown as Record<string, unknown>).openDatabase,
        isSafari: /Safari/.test(navigator.userAgent) && !/Chrome|Chromium|Edg/.test(navigator.userAgent),
        hasFetch: fetch.toString().includes('[native code') },
      localStorage: { isSupportLStorage: true, size: storageSize, write: true },
      storageQuotaStatus: { usage: estimate?.usage, quota: estimate?.quota, isPrivate: Boolean(estimate?.quota && estimate.quota < 120000000) },
    },
    performance: { timeOrigin: performance.timeOrigin, usedJSHeapSize: 'unsupport',
      navigationTiming: { name: performance.getEntriesByType('navigation')[0]?.name, guleStart: 'none', guleDuration: 'none' } },
    innerWidth, innerHeight, outerWidth, outerHeight,
    request_host: 'resources', request_pathname: '/main.asar/main.html',
    browser: { t: String(Date.now()).split('').reverse().join(''), bit_protocol: 'false', bit_helper: false },
    notificationPermission: typeof Notification === 'undefined' ? 'none' : Notification.permission,
  };
  const bytes = new TextEncoder().encode(JSON.stringify(environment));
  return { encrypted: Array.from(bytes, byte => (byte ^ 5).toString(16)).join('') };
};
window.__qishuiRequest = request => new Promise((resolve, reject) => {
  const xhr = new XMLHttpRequest();
  xhr.open(request.method, request.url, true);
  Object.entries(request.headers).forEach(([name, value]) => xhr.setRequestHeader(name, value));
  xhr.timeout = request.timeout || 30000;
  xhr.onload = () => resolve({ status: xhr.status, body: xhr.responseText });
  xhr.onerror = () => reject(new Error(xhr.modoError || '汽水请求发送失败'));
  xhr.ontimeout = () => reject(new Error('汽水请求超时'));
  xhr.send(request.body);
});

let cancelVerification: (() => void) | undefined;
window.__qishuiCancelSecondVerify = () => cancelVerification?.();
document.querySelector('#cancel')?.addEventListener('click', () => window.__qishuiCancelSecondVerify());

let verificationDependencies: Promise<void> | undefined;
async function prepareVerification(): Promise<void> {
  if (!verificationDependencies) verificationDependencies = (async () => {
    await loadScript(reactResource);
    await loadScript(reactDomResource);
    const globals = window as unknown as Record<string, unknown>;
    globals.ucSecondVerifyReact = globals.React;
    globals.ucSecondVerifyReactDom = globals.ReactDOM;
  })().catch(error => { verificationDependencies = undefined; throw error; });
  await verificationDependencies;
}
window.__qishuiSecondVerify = async (initial, options) => {
  await prepareVerification();
  let decision: Decision = { ...initial };
  if (decision.verify_from === 'verify_center') {
    const params: Record<string, unknown> = { ...decision, ...options.generalParams, aid: 386088 };
    delete params.is_login;
    const body = new URLSearchParams(Object.entries(params).filter(([, v]) => v != null)
      .map(([k, v]) => [k, typeof v === 'object' ? JSON.stringify(v) : String(v)]));
    const request: PassportRequest = { method: 'POST', url: 'https://api.qishui.com/passport/safe/pack_verify_ways_data/?aid=386088',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded', 'x-tt-passport-verify-portrait': String(decision.verify_portrait_id || '') }, body: body.toString() };
    const response = await window.__qishuiRequest(request);
    if (response.status !== 200) throw new Error('二次验证决策请求失败');
    const envelope = JSON.parse(response.body);
    decision = { ...decision, ...(envelope.data || envelope) };
  }
  if (typeof decision.url !== 'string') throw new Error('二次验证缺少组件地址');
  const url = new URL(decision.url);
  if (url.protocol !== 'https:' || !['zijieapi.com', 'byteimg.com', 'bytedance.com', 'qishui.com', 'bytedance.net', 'snssdk.com'].some(host => url.hostname === host || url.hostname.endsWith('.' + host))) {
    throw new Error('二次验证组件域名不受支持：' + url.hostname);
  }
  if (!window.ucWebSecondVerify) await loadScript(url.href);
  if (!window.ucWebSecondVerify) throw new Error('二次验证组件未就绪');
  return new Promise(resolve => {
    let settled = false;
    const finish = (value: { status: boolean; message?: string }) => {
      if (settled) return;
      settled = true; cancelVerification = undefined; clearTimeout(timer); resolve(value);
    };
    const timer = window.setTimeout(() => finish({ status: false, message: '二次验证超时' }), 150000);
    cancelVerification = () => finish({ status: false, message: '已取消验证' });
    let events = decision.event_params;
    if (typeof events === 'string') { try { events = JSON.parse(events); } catch { events = {}; } }
    window.ucWebSecondVerify!({
      ...decision, event_params: events || {}, aid: 386088, isNewVerifyUI: true,
      generalParams: options.generalParams, verifyFinishCallback: finish,
      newSecondVerifyWebOptions: { host: 'https://api.qishui.com', verifyAppName: '汽水音乐移动端' },
      newSecondVerificationCall: { reportAppLog: () => {} },
      fun: decision.verify_from === 'verify_center' ? 'verify_center' : 'verify', uc_account_verify_version: '1.0.29',
    });
  });
};

async function bootstrap(): Promise<void> {
  installTransport();
  await loadScript(bdmsResource);
  await loadScript(glueResource);
  window._SdkGlueInit({ self: { aid: 386088, pageId: 24554 }, bdms: { aid: 386088, paths: ['/passport'] } });
  installLoginFlow();
}
void bootstrap().catch(error => parent.postMessage({ source: 'modo-qishui-start-error', error: String(error) }, location.origin));
