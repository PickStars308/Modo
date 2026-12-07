<script setup lang="ts">
import { cancelQishuiLogin, qishuiAuthCall } from '../lib/qishuiAuth';
import QRCode from 'qrcode';
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue';
import PlatformIcon from '../components/PlatformIcon.vue';
import {
  fetchSession, qqLoginStatus, kugouLoginStatus, qishuiStatus,
  requestQr, pollQr, qqMusicQr, qqMusicExchange, kugouQr, kugouQrCheck,
  qishuiCarQr, qishuiCarQrCheck,
} from '../lib/api';
import { connectQqQr, type QqConnection, type QqEvent } from '../lib/qqMqtt';
import { isMobile } from '../lib/platform';

const props = defineProps<{ embedded?: boolean; platform?: string; returnAfterConnect?: boolean }>();
const emit = defineEmits<{ close: [] }>();
const platforms = [
  { id: 'netease', name: '网易云音乐', mark: '易', desktopOnly: false },
  { id: 'qq', name: 'QQ音乐', mark: 'Q', desktopOnly: false },
  { id: 'kugou', name: '酷狗音乐', mark: '狗', desktopOnly: false },
  { id: 'qishui', name: '汽水音乐', mark: '水', desktopOnly: false },
] as const;
const unavailable = (platform: { desktopOnly: boolean }): boolean => isMobile && platform.desktopOnly;
function blocked(id: PlatformId): boolean {
  const platform = platforms.find(item => item.id === id);
  return Boolean(platform && unavailable(platform));
}
type PlatformId = typeof platforms[number]['id'];
type LoginState = 'idle' | 'loading' | 'waiting' | 'scanned' | 'connected' | 'expired' | 'error';
const active = ref<PlatformId | null>(null);
const current = computed(() => platforms.find(platform => platform.id === active.value));
const states = reactive<Record<PlatformId, LoginState>>({ netease: 'idle', qq: 'idle', kugou: 'idle', qishui: 'idle' });
const linked = reactive<Record<PlatformId, boolean>>({ netease: false, qq: false, kugou: false, qishui: false });
const image = ref('');
const message = ref('');
const qishuiWebLogin = ref(false);

const loadingSessions = ref(true);
const diagram = ref<HTMLElement>();
const wires = ref<SVGSVGElement>();
const hub = ref<HTMLElement>();
const pins = ref<HTMLButtonElement[]>([]);
const hubSocket = ref<SVGCircleElement>();
const anchors = ref<{ pins: Partial<Record<PlatformId, { x: number; y: number }>>; hub: { x: number; y: number } }>();
let resizeObserver: ResizeObserver | undefined;
const drag = ref<{ id: PlatformId; pointer: number; x: number; y: number; width: number; height: number } | null>(null);
let generation = 0;
let timer: number | undefined;
let connection: QqConnection | undefined;
let connectionAbort: AbortController | undefined;
let qqRecoveries = 0;
let disposed = false;
sessionStorage.removeItem('modo.qishuiQrRetryAt');
const selectedState = computed(() => active.value ? states[active.value] : 'idle');
const targetReady = computed(() => {
  if (!drag.value || !hub.value) return false;
  const box = hub.value.getBoundingClientRect();
  return drag.value.x >= box.left - 18 && drag.value.x <= box.right + 18 &&
    drag.value.y >= box.top - 18 && drag.value.y <= box.bottom + 18;
});
const statusText = computed(() => {
  if (message.value) return message.value;
  if (selectedState.value === 'connected') return '连接成功，音乐平台已接入 MODO';
  if (selectedState.value === 'loading') return '正在建立连接并获取二维码…';
  if (selectedState.value === 'scanned') return '已扫码，请在手机上确认登录';
  if (selectedState.value === 'waiting') return `打开${current.value?.name}，扫描二维码并确认`;
  if (selectedState.value === 'expired') return '二维码已过期，即将自动更新…';
  return '拖动服务器右侧的引脚，连接到 MODO 网络节点';
});
function measureAnchors(): void {
  const bounds = wires.value?.getBoundingClientRect();
  const socket = hubSocket.value?.getBoundingClientRect();
  if (!bounds?.width || !bounds.height || !socket) return;
  const center = (box: DOMRect) => ({
    x: (box.left + box.width / 2 - bounds.left) / bounds.width * 100,
    y: (box.top + box.height / 2 - bounds.top) / bounds.height * 100,
  });
  const measured: Partial<Record<PlatformId, { x: number; y: number }>> = {};
  for (const pin of pins.value) {
    const id = pin.dataset.platform as PlatformId;
    measured[id] = center(pin.getBoundingClientRect());
  }
  anchors.value = { pins: measured, hub: center(socket) };
}

function lineMid(index: number): { x: number; y: number } | null {
  const start = anchors.value?.pins[platforms[index].id];
  const end = anchors.value?.hub;
  if (!start || !end) return null;
  return { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 };
}
function linePath(index: number, endpoint?: { x: number; y: number }): string {
  const start = anchors.value?.pins[platforms[index].id];
  const end = endpoint ?? anchors.value?.hub;
  if (!start || !end) return '';
  const bend = Math.max(10, Math.abs(end.x - start.x) * .45);
  return `M ${start.x} ${start.y} C ${start.x + bend} ${start.y}, ${end.x - bend} ${end.y}, ${end.x} ${end.y}`;
}
const draggingPath = computed(() => {
  if (!drag.value || !diagram.value) return '';
  const box = wires.value?.getBoundingClientRect();
  if (!box?.width || !box.height) return '';
  return linePath(platforms.findIndex(platform => platform.id === drag.value!.id), {
    x: (drag.value.x - box.left) / box.width * 100,
    y: (drag.value.y - box.top) / box.height * 100,
  });
});

function stopLogin(): void {
  cancelQishuiLogin();
  generation++;
  window.clearTimeout(timer);
  timer = undefined;
  connection?.close();
  connection = undefined;
  connectionAbort?.abort();
  connectionAbort = undefined;
}
function close(): void {
  stopLogin();
  emit('close');
}
function connected(id: PlatformId): void {
  if (blocked(id)) return;
  linked[id] = true;
  states[id] = 'connected';
  message.value = '';
  stopLogin();
  localStorage.setItem('modo.platform', id);
  window.dispatchEvent(new Event('modo-platform-connected'));
  if (props.returnAfterConnect) emit('close');
}
function schedule(task: () => void, delay: number): void {
  window.clearTimeout(timer);
  timer = window.setTimeout(task, delay);
}
function retryExpired(id: PlatformId, token: number): void {
  states[id] = 'expired';
  schedule(() => { if (token === generation) void beginLogin(id, false, qishuiWebLogin.value); }, 1400);
}
async function handleQq(event: QqEvent, token: number, qrcodeId: string): Promise<void> {
  if (token !== generation || disposed) return;
  if (event.type === 'scanned') states.qq = 'scanned';
  if (event.type === 'cookies') {
    states.qq = 'scanned';
    const cookies = (event.payload?.cookies ?? {}) as Record<string, { value?: unknown }>;
    const uin = cookies.qqmusic_uin?.value, key = cookies.qqmusic_key?.value;
    if (uin === undefined || key === undefined) {
      message.value = '扫码响应缺少登录凭证，请重新连接';
      states.qq = 'error';
      stopLogin();
      return;
    }
    connection?.close();
    connection = undefined;
    try {
      await qqMusicExchange(String(uin), String(key), qrcodeId);
      if (token === generation && !disposed) connected('qq');
    } catch (error) {
      if (token !== generation || disposed) return;
      message.value = String(error);
      states.qq = 'error';
    }
  }
  if (event.type === 'timeout' || event.type === 'canceled' || event.type === 'loginFailed') {
    connection?.close();
    connection = undefined;
    retryExpired('qq', token);
  }
  if (event.type === 'connectionLost') {
    connection?.close();
    connection = undefined;
    image.value = '';
    if (qqRecoveries++ >= 2) {
      states.qq = 'error';
      message.value = 'QQ音乐连接不稳定，请稍后重新连接';
      return;
    }
    states.qq = 'loading';
    message.value = '连接中断，正在自动重新建立连接…';
    schedule(() => { if (token === generation) void beginLogin('qq', true); }, 2000 * qqRecoveries);
  }
}
async function beginLogin(id: PlatformId, recovering = false, webLogin = false): Promise<void> {
  if (loadingSessions.value || disposed) return;
  stopLogin();
  if (!recovering) qqRecoveries = 0;
  if (active.value && !linked[active.value]) states[active.value] = 'idle';
  active.value = id;
  qishuiWebLogin.value = id === 'qishui' && webLogin;
  image.value = '';
  message.value = '';
  if (linked[id]) {
    states[id] = 'connected';
    return;
  }
  const token = generation;
  states[id] = 'loading';
  try {
    let key = '';
    if (id === 'netease') {
      const qr = await requestQr();
      if (token !== generation || disposed) return;
      key = qr.key;
      const data = await QRCode.toDataURL(qr.url, { width: 360, margin: 1, errorCorrectionLevel: 'H' });
      if (token !== generation || disposed) return;
      image.value = data;
    } else if (id === 'kugou') {
      const qr = await kugouQr();
      if (token !== generation || disposed) return;
      key = qr.key;
      image.value = qr.image;
    } else if (id === 'qishui') {
      const data = webLogin
        ? await QRCode.toDataURL((await qishuiAuthCall<{ scanUrl: string }>('qr')).scanUrl, { width: 360, margin: 4 })
        : (await qishuiCarQr()).image;
      if (token !== generation || disposed) return;
      if (!data) throw new Error('汽水扫码入口未返回二维码图片');
      image.value = data;
    } else {
      const qr = await qqMusicQr();
      if (token !== generation || disposed) return;
      connectionAbort = new AbortController();
      const socket = await connectQqQr(qr.qrcodeId, event => void handleQq(event, token, qr.qrcodeId), connectionAbort.signal);
      if (token !== generation || disposed || states.qq !== 'loading' && states.qq !== 'scanned') socket.close();
      else {
        connection = socket;
        image.value = qr.image;
        if (states.qq === 'loading') states.qq = 'waiting';
      }
      return;
    }
    states[id] = 'waiting';
    let attempts = 0, failures = 0;
    const poll = async (): Promise<void> => {
      if (token !== generation || disposed) return;
      let delay = id === 'qishui' ? 5000 : 2000;
      try {
        if (++attempts > (id === 'qishui' ? 45 : 100)) {
          retryExpired(id, token);
          return;
        }
        if (id === 'netease') {
          const result = await pollQr(key);
          if (token !== generation || disposed) return;
          if (result.code === 803) { connected(id); return; }
          if (result.code === 800) { retryExpired(id, token); return; }
          states[id] = result.code === 802 ? 'scanned' : 'waiting';
        } else if (id === 'kugou') {
          const result = await kugouQrCheck(key);
          if (token !== generation || disposed) return;
          if (result.status === 4) { connected(id); return; }
          if (result.status === 0) { retryExpired(id, token); return; }
          states[id] = result.status === 2 ? 'scanned' : 'waiting';
        } else {
          const result = webLogin ? await qishuiAuthCall<Awaited<ReturnType<typeof qishuiCarQrCheck>>>('check') : await qishuiCarQrCheck();
          if (token !== generation || disposed) return;
          if (result.loggedIn) { connected(id); return; }
          if (['expired', '0', 'cancel'].includes(result.status)) { retryExpired(id, token); return; }
          if (result.status === 'confirmed' || result.status === 'error') {
            if (id === 'qishui' && result.errorCode === 7) {
              states[id] = 'waiting';
              message.value = result.message || '';
              // 上游限流时按服务端建议退避，避免继续高频轮询把限流窗口拉长。
              delay = result.retryAfter && result.retryAfter > 0 ? result.retryAfter : 60000;
            } else {
              states[id] = 'error';
              message.value = result.message || '登录凭证换取失败，请重新连接';
              return;
            }
          }
          states[id] = ['scanned', '2', 'scanned_confirm'].includes(result.status) ? 'scanned' : 'waiting';
          message.value = '';

        }
        failures = 0;
      } catch (error) {
        if (token !== generation || disposed) return;
        if (id === 'qishui') {
          states[id] = 'error';
          message.value = String(error);
          cancelQishuiLogin();
          return;
        }
        if (++failures >= 4) {
          states[id] = 'error';
          message.value = '连接暂时中断，请重新连接';
          return;
        }
        delay = 4000 * failures;
      }
      if (token === generation && !disposed) schedule(() => void poll(), delay);
    };
    schedule(() => void poll(), id === 'qishui' ? 8000 : 1500);
  } catch (error) {
    if (token !== generation || disposed) return;
    states[id] = 'error';
    message.value = String(error);
  }
}
function startDrag(event: PointerEvent, id: PlatformId): void {
  if (loadingSessions.value || blocked(id) || event.button !== 0) return;
  const box = diagram.value?.getBoundingClientRect();
  if (!box) return;
  measureAnchors();
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  drag.value = { id, pointer: event.pointerId, x: event.clientX, y: event.clientY, width: box.width, height: box.height };
}
function moveDrag(event: PointerEvent): void {
  if (drag.value?.pointer !== event.pointerId) return;
  drag.value.x = event.clientX;
  drag.value.y = event.clientY;
}
function endDrag(event: PointerEvent): void {
  if (!drag.value || drag.value.pointer !== event.pointerId) return;
  moveDrag(event);
  const id = drag.value.id, accepted = targetReady.value;
  drag.value = null;
  if (accepted) void beginLogin(id);
}
function cancelDrag(): void { drag.value = null; }
onMounted(async () => {
  measureAnchors();
  resizeObserver = new ResizeObserver(measureAnchors);
  if (diagram.value) resizeObserver.observe(diagram.value);
  if (hub.value) resizeObserver.observe(hub.value);
  for (const pin of pins.value) resizeObserver.observe(pin);
  const sessions = await Promise.allSettled([fetchSession(), qqLoginStatus(), kugouLoginStatus(), qishuiStatus()]);
  if (disposed) return;
  sessions.forEach((result, index) => {
    if (result.status === 'fulfilled' && result.value.loggedIn) {
      linked[platforms[index].id] = true;
      states[platforms[index].id] = 'connected';
    }
  });
  loadingSessions.value = false;
});
onBeforeUnmount(() => {
  disposed = true;
  resizeObserver?.disconnect();
  stopLogin();
});
</script>

<template>
  <div class="box-border flex min-h-0 min-w-0 flex-1 flex-col p-6 text-ink [@media(max-width:700px),(max-height:520px)]:p-3.5" >
    <header class="mb-4 flex flex-none items-start justify-between gap-4 [@media(max-width:700px),(max-height:520px)]:mb-2.5">
      <div>
        <h1 class="m-0 text-xl font-[650] [@media(max-width:700px),(max-height:520px)]:text-base">平台接入</h1>
        <p class="mb-0 mt-1.5 text-xs text-white/50 [@media(max-width:700px),(max-height:520px)]:text-[10px]">把服务器引脚拖到 MODO，连接你的音乐。</p>
      </div>
      <button type="button" class="grid h-[30px] w-[30px] flex-none cursor-pointer place-items-center rounded-full border-0 bg-white/5 p-1.5
        text-inherit [&>svg]:h-[18px] [&>svg]:w-[18px]" aria-label="关闭平台接入" @click="close">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true">
          <path d="m6 6 12 12M18 6 6 18" />
        </svg>
      </button>
    </header>
    <div class="grid min-h-0 flex-1 grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)] gap-5
      [@media(max-width:700px),(max-height:520px)]:gap-2.5
      [@media(max-width:700px),(max-height:520px)]:grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)]
      max-[420px]:!grid-cols-[minmax(0,1fr)_minmax(0,.85fr)] max-[420px]:!gap-1.5">
      <section ref="diagram" class="relative min-h-[240px] overflow-hidden rounded-[18px] border border-white/6
        bg-[radial-gradient(#ffffff16_1px,transparent_1px)] [background-size:17px_17px]
        [@media(max-width:700px),(max-height:520px)]:min-h-[230px]" aria-label="音乐平台连接图">
        <svg ref="wires" class="pointer-events-none absolute inset-0 h-full w-full" viewBox="0 0 100 100" preserveAspectRatio="none" fill="none"
          aria-hidden="true">
          <path v-for="(platform, index) in platforms" :key="platform.id" :d="linePath(index)"
            class="[stroke-width:1.2] [vector-effect:non-scaling-stroke]"
            :class="unavailable(platform) ? 'opacity-70 stroke-[#f56c6c] [stroke-dasharray:3_3]' : linked[platform.id] ? 'opacity-100 stroke-[#70dfaa] [stroke-width:1.8]' : active === platform.id ? 'opacity-80 stroke-[#d4d9e7] [stroke-dasharray:5_5] animate-platform-cable motion-reduce:animate-none' : 'opacity-0 stroke-white/8'" />
          <path v-if="drag" :d="draggingPath" class="[stroke-width:1.2] [vector-effect:non-scaling-stroke] opacity-80 stroke-[#d4d9e7] [stroke-dasharray:5_5]
            animate-platform-cable motion-reduce:animate-none" />
        </svg>
        <template v-for="(platform, index) in platforms" :key="platform.id + '-cross'">
          <div v-if="unavailable(platform) && lineMid(index)" class="pointer-events-none absolute z-10 grid h-4 w-4 -translate-x-1/2 -translate-y-1/2 place-items-center
            rounded-full border border-[#f56c6c] bg-[#0b0b0d] text-[#f56c6c]"
            :style="{ left: lineMid(index)!.x + '%', top: lineMid(index)!.y + '%' }" aria-hidden="true">
            <svg class="h-2 w-2 fill-none stroke-current [stroke-width:2.6]" viewBox="0 0 24 24"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </div>
        </template>
        <div v-for="(platform, index) in platforms" :key="platform.id" class="group absolute left-[6%] h-[58px] w-[36%] -translate-y-1/2 rounded-[9px] border border-white/15
          bg-[linear-gradient(125deg,#ffffff13,#ffffff04)] shadow-[0_5px_16px_#0002]
          [@media(max-width:700px),(max-height:520px)]:h-11 [@media(max-width:700px),(max-height:520px)]:rounded-md
          max-[420px]:left-[5%] max-[420px]:w-[37%]"
          :style="{ top: (18 + index * 21) + '%' }"
          :class="unavailable(platform) ? '!border-[#f56c6c66]' : active === platform.id ? '!border-[#d5defc90]' : ''">
          <button type="button" class="grid h-full w-full grid-cols-[22px_minmax(0,1fr)] content-center items-center gap-x-[7px] gap-y-[5px]
            rounded-[inherit] border-0 bg-transparent p-[9px] text-left text-inherit
            [@media(max-width:700px),(max-height:520px)]:grid-cols-[16px_minmax(0,1fr)]
            [@media(max-width:700px),(max-height:520px)]:p-1.5 [@media(max-width:700px),(max-height:520px)]:gap-1
            max-[420px]:!grid-cols-1" :disabled="loadingSessions || unavailable(platform)"
            @click="linked[platform.id] && beginLogin(platform.id)">
            <PlatformIcon :platform="platform.id" :mark="platform.mark" class="h-[22px] w-[22px] [@media(max-width:700px),(max-height:520px)]:h-4
              [@media(max-width:700px),(max-height:520px)]:w-4 max-[420px]:hidden" />
            <span class="flex min-w-0 items-center gap-1 whitespace-nowrap text-[11px] [@media(max-width:700px),(max-height:520px)]:text-[9px] max-[420px]:!text-[8px]">
              <span class="relative" :class="unavailable(platform) ? 'text-[#f56c6c]' : ''">{{ platform.name }}
                <span v-if="unavailable(platform)" aria-hidden="true"
                  class="pointer-events-none absolute left-0 top-1/2 w-full border-t border-dashed border-[#f56c6c]"></span>
              </span>
              <svg v-if="unavailable(platform)" class="h-2.5 w-2.5 flex-none fill-none stroke-[#f56c6c] [stroke-width:2.4]"
                viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
            </span>
            <span class="col-span-full flex items-center gap-[3px] [&>i]:h-0.5 [&>i]:w-[16%] [&>i]:bg-white/22"><i></i><i></i><i></i><span class="ml-auto h-1 w-1 rounded-full" :class="linked[platform.id] ? 'bg-[#70dfaa] shadow-[0_0_7px_#70dfaa80]' : 'bg-white/27'"></span></span>
          </button>
          <button ref="pins" :data-platform="platform.id" type="button" class="absolute right-[-12px] top-1/2 grid h-[30px] w-6 -translate-y-1/2 cursor-grab touch-none
            place-items-center border-0 bg-transparent p-0 text-inherit active:cursor-grabbing
            focus-visible:rounded-[5px] focus-visible:outline-2 focus-visible:outline-[var(--accent)]
            focus-visible:outline-offset-2 disabled:cursor-not-allowed" :disabled="loadingSessions || unavailable(platform)"
            :aria-label="'拖动或按回车连接' + platform.name" :title="'拖动连接 ' + platform.name"
            @pointerdown.prevent="startDrag($event, platform.id)" @pointermove="moveDrag" @pointerup="endDrag"
            @pointercancel="cancelDrag" @lostpointercapture="cancelDrag"
            @keydown.enter.prevent="beginLogin(platform.id)" @keydown.space.prevent="beginLogin(platform.id)">
            <span class="h-2.5 w-2.5 rounded-[3px] border"
              :class="unavailable(platform) ? 'border-[#f56c6c] bg-[#494d58]' : linked[platform.id] ? 'border-[#70dfaa] bg-[#70dfaa]' : platform.id === props.platform ? 'border-white/70 bg-[#494d58]' : 'border-[#d8deea] bg-[#494d58]'"></span>
          </button>
        </div>
        <div ref="hub" class="pointer-events-none absolute left-[80%] top-1/2 flex w-[29%] max-w-[120px] -translate-x-1/2
          -translate-y-1/2 flex-col items-center transition-[color,filter] duration-180 [&>svg]:max-h-[110px]
          [&>svg]:w-full max-[420px]:w-[25%]" :class="targetReady ? 'text-[#70dfaa] [filter:drop-shadow(0_0_9px_#70dfaa50)]' : 'text-[#b9c7df]'">
          <svg viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-width="1.2" aria-hidden="true">
            <circle cx="32" cy="32" r="24" />
            <ellipse cx="32" cy="32" rx="11" ry="24" />
            <path d="M8 32h48M13 18h38M13 46h38" />
            <circle ref="hubSocket" cx="8" cy="32" r="3" fill="currentColor" stroke="none" />
          </svg>
          <strong class="mt-[5px] text-base tracking-[.12em] [@media(max-width:700px),(max-height:520px)]:text-xs">MODO</strong><span class="mt-[3px] text-[10px] text-white/44 [@media(max-width:700px),(max-height:520px)]:text-[9px]">音乐网络</span>
        </div>
        <p class="pointer-events-none absolute inset-x-2 bottom-[9px] m-0 text-center text-[10px] text-white/38
          [@media(max-width:700px),(max-height:520px)]:text-[9px] max-[420px]:!text-[8px]">{{ loadingSessions ? '正在读取连接状态…' : drag ? '拖到网络节点后松开' : '拖拽引脚连接 · 绿色表示已接入' }}</p>
      </section>
      <section class="flex min-h-0 min-w-0 flex-col items-center justify-center overflow-y-auto p-3 text-center
        [@media(max-width:700px),(max-height:520px)]:p-[3px]" aria-live="polite" :aria-busy="selectedState === 'loading'">
        <template v-if="current">
          <div v-if="selectedState === 'connected'" class="w-[min(60%,110px)] text-[#70dfaa] [&>svg]:w-full">
            <svg viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
              <circle cx="32" cy="32" r="25" />
              <path d="m19 32 9 9 18-20" />
            </svg>
          </div>
          <div v-else class="relative box-border grid aspect-square w-[min(100%,220px,40vh)] flex-none place-items-center rounded-[14px] border
            border-white/15 p-[9px]" :class="image && selectedState !== 'expired' ? 'bg-white' : 'bg-white/4'">
            <img v-if="image && selectedState !== 'expired'" :src="image" :alt="current.name + '登录二维码'" class="h-full w-full object-contain [image-rendering:pixelated]" />
            <PlatformIcon v-if="image && selectedState !== 'expired' && !qishuiWebLogin" :platform="current.id" :mark="current.mark"
              class="pointer-events-none absolute left-1/2 top-1/2 box-border h-[15%] w-[15%] -translate-x-1/2 -translate-y-1/2 rounded-[4px] bg-white p-[3px]" />
            <span v-if="!image || selectedState === 'expired'" class="w-[42%] text-white/33 [&>svg]:block [&>svg]:w-full" :class="{ 'animate-platform-qr motion-reduce:animate-none': selectedState === 'loading' }">
              <svg viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                <path
                  d="M4 15V4h11M25 4h11v11M36 25v11H25M15 36H4V25M12 12h5v5h-5zm12 0h5v5h-5zM12 24h5v5h-5zm12 0h5v5h-5z" />
              </svg>
            </span>
          </div>
          <p class="mb-0 mt-[15px] max-w-[25em] text-xs leading-[1.7] text-white/63 [overflow-wrap:anywhere]
            [@media(max-width:700px),(max-height:520px)]:text-[10px]
            [@media(max-width:700px),(max-height:520px)]:mt-[9px]">{{ statusText }}</p>
          <span v-if="selectedState === 'waiting' || selectedState === 'scanned'"
            class="mt-2.5 flex items-center gap-1.5 text-[10px] text-white/38 [&>i]:h-[5px] [&>i]:w-[5px] [&>i]:rounded-full
              [&>i]:bg-[#b9c7df] [&>i]:animate-platform-qr motion-reduce:[&>i]:animate-none
              [@media(max-width:700px),(max-height:520px)]:text-[9px]"><i></i>自动检查扫码状态</span>
          <button v-if="selectedState === 'error'" type="button" class="mt-3 cursor-pointer rounded-lg border border-white/15 bg-white/5 px-3.5 py-1.5 text-inherit"
            @click="beginLogin(current.id, false, qishuiWebLogin)">重新连接</button>
          <button v-if="current.id === 'qishui' && selectedState !== 'connected' && selectedState !== 'scanned'"
            type="button" class="mt-2 cursor-pointer text-xs text-white/65 underline underline-offset-4"
            @click="beginLogin('qishui', false, !qishuiWebLogin)">{{ qishuiWebLogin ? '切换到车机扫码' : '试用电脑端扫码' }}</button>
        </template>
        <template v-else>
          <svg class="w-[58px] text-white/33" viewBox="0 0 64 64" fill="none" stroke="currentColor" stroke-width="1.5"
            aria-hidden="true">
            <rect x="7" y="9" width="20" height="15" rx="3" />
            <rect x="37" y="40" width="20" height="15" rx="3" />
            <path d="M17 24v15q0 8 8 8h12M37 47l-5-5m5 5-5 5" />
          </svg>
          <h2 class="mb-4 mt-2.5 text-[17px] font-semibold [@media(max-width:700px),(max-height:520px)]:mb-[9px]
            [@media(max-width:700px),(max-height:520px)]:mt-1.5
            [@media(max-width:700px),(max-height:520px)]:text-[13px]">等待连接</h2>
          <p class="mb-0 mt-[15px] max-w-[25em] text-xs leading-[1.7] text-white/63 [overflow-wrap:anywhere]
            [@media(max-width:700px),(max-height:520px)]:text-[10px]
            [@media(max-width:700px),(max-height:520px)]:mt-[9px]">{{ statusText }}</p>
        </template>
      </section>
    </div>
  </div>
</template>
