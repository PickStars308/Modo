import type { Identity, Envelope, Decision } from './types';
export function installLoginFlow(): void {
  const ready = (async () => {
    const deadline = Date.now() + 20000;
    while (!window.bdms) {
      if (Date.now() > deadline) throw new Error('汽水安全组件加载超时');
      await new Promise(resolve => setTimeout(resolve, 100));
    }
    const identity = await window.modoHost('identity', {}) as unknown as Identity;
    const browser = await window.__qishuiBrowserInfo();
    return { identity, browser };
  })();
  let qrToken = '';
  let generation = 0;
  async function request(path: string, body: Record<string, string> | null, extra: Record<string, string> = {}): Promise<Envelope> {
    const { identity, browser } = await ready;
    const query = new URLSearchParams({ ...identity.params, ...extra,
      account_sdk_source_info: browser.encrypted,
      msToken: localStorage.getItem('xmst') || '', biz_trace_id: crypto.randomUUID().replace(/-/g, '').slice(0, 8) });
    const headers: Record<string, string> = { Accept: 'application/json, text/javascript',
      'x-tt-passport-verify-portrait': identity.portrait,
      'x-tt-passport-trace-id': query.get('biz_trace_id') || '' };
    if (body) headers['Content-Type'] = 'application/x-www-form-urlencoded';
    const response = await window.__qishuiRequest({ method: body ? 'POST' : 'GET',
      url: 'https://api.qishui.com' + path + '?' + query,
      headers, body: body ? new URLSearchParams(body).toString() : null, timeout: 30000 });
    if (response.status < 200 || response.status >= 400) throw new Error('汽水登录 HTTP ' + response.status);
    return JSON.parse(response.body);
  }
  window.modoQr = async () => {
    const own = ++generation;
    const envelope = await request('/passport/web/get_qrcode/', null, { next: 'https://api.qishui.com', need_logo: 'false', need_short_url: 'false' });
    const data = envelope.data || {};
    if (Number(data.error_code) !== 0 || !data.token) throw new Error('汽水二维码生成失败：' + (data.description || envelope.message));
    if (own !== generation) throw new Error('二维码请求已取消');
    qrToken = data.token;
    const index = new URL(data.qrcode_index_url || '');
    const scan = new URL('https://bff-pc.qishui.com/light/invoke/scan_login');
    const scanToken = index.searchParams.get('token');
    if (!scanToken) throw new Error('二维码缺少扫码令牌');
    scan.searchParams.set('token', scanToken);
    const { identity } = await ready;
    scan.searchParams.set('os', 'Windows'); scan.searchParams.set('computer_name', identity.computerName);
    return { image: '', key: qrToken, kind: 'pc', scanUrl: scan.href };
  };
  window.modoCheck = async () => {
    const own = generation;
    const body = { need_logo: 'false', need_short_url: 'false', is_frontier: 'true', token: qrToken, is_new_login: '1', next: 'https://api.qishui.com' };
    let envelope = await request('/passport/web/check_qrconnect/', body);
    let data = envelope.data || {};
    if (Number(data.error_code) === 2046) {
      await window.modoHost('verification', { visible: true });
      try {
        const { identity } = await ready;
        const decision: Decision = { ...envelope, ...data };
        delete decision.data;
        decision.verify_portrait_id ||= identity.portrait;
        const result = await window.__qishuiSecondVerify(decision, { generalParams: identity.params });
        if (!result?.status) throw new Error(result?.message || '二次验证未完成');
        let biz: Record<string, string> | string = decision.biz_params || {};
        if (typeof biz === 'string') { try { biz = JSON.parse(biz); } catch { biz = Object.fromEntries(new URLSearchParams(biz)); } }
        envelope = await request('/passport/web/check_qrconnect/', { ...body, ...(typeof biz === 'object' && biz !== null ? biz : {}) }, { isResend: 'true' });
        data = envelope.data || {};
      } finally { await window.modoHost('verification', { visible: false }); }
    }
    if (own !== generation) throw new Error('二维码请求已取消');
    if (Number(data.error_code) !== 0) return { status: 'error', loggedIn: false, errorCode: data.error_code,
      message: '汽水登录失败（' + data.error_code + '）：' + (data.description || envelope.message || '未知错误') };
    return window.modoHost('complete', { data });
  };
  addEventListener('message', async (event: MessageEvent) => {
    if (event.source !== parent || event.origin !== location.origin || event.data?.source !== 'modo-qishui-call') return;
    const { id, method } = event.data;
    try {
      const value = method === 'qr' ? await window.modoQr() : method === 'check' ? await window.modoCheck() : (() => { generation++; window.__qishuiCancelSecondVerify(); return true; })();
      parent.postMessage({ source: 'modo-qishui-result', id, value }, location.origin);
    } catch (error) { parent.postMessage({ source: 'modo-qishui-result', id, error: String(error instanceof Error ? error.message : error) }, location.origin); }
  });
  parent.postMessage({ source: 'modo-qishui-ready' }, location.origin);
}