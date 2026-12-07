// Turns a QQ Music APE stream into something an `<audio>` element can play.
//
// The Go media endpoint (`/media/ape/<mid>`) serves the raw Monkey's Audio
// bytes. The browser cannot decode APE, so the bytes go through the wasm build
// of `oxideav-ape` on a worker thread and come back as a WAV blob, giving us a
// full-length, seekable source URL instead of the 30-second data URI the Tauri
// build was limited to.
import { decodeApeToWav } from './apeWasm';
import type { ApeWorkerJob, ApeWorkerReply } from '../workers/apeWorker';

/**
 * How many decoded tracks stay cached. Each entry holds a ~40 MB blob, so the
 * cache is deliberately small; the browser can still serve the blob after the
 * object URL is revoked only while it is loaded, hence keeping a few extra.
 */
const CACHE_LIMIT = 4;

/** mid → object URL of the decoded WAV. Insertion order = eviction order. */
const blobUrls = new Map<string, string>();

/** mid → in-flight decode, so two players share one decode. */
const inflight = new Map<string, Promise<string>>();

interface PendingDecode {
  resolve: (wav: ArrayBuffer) => void;
  reject: (error: Error) => void;
}

const pendingDecodes = new Map<number, PendingDecode>();

let worker: Worker | null = null;
let workerUnavailable = false;
let nextJobId = 1;

/** Creates the decode worker on first use; returns null when unavailable. */
function ensureWorker(): Worker | null {
  if (worker) return worker;
  if (workerUnavailable) return null;
  try {
    worker = new Worker(new URL('../workers/apeWorker.ts', import.meta.url), { type: 'module' });
  } catch {
    // No module-worker support: fall back to decoding on the main thread.
    workerUnavailable = true;
    worker = null;
    return null;
  }

  worker.onmessage = (event: MessageEvent<ApeWorkerReply>): void => {
    const reply = event.data;
    const entry = pendingDecodes.get(reply.id);
    if (!entry) return;
    pendingDecodes.delete(reply.id);
    if (reply.ok) entry.resolve(reply.wav);
    else entry.reject(new Error(reply.error));
  };

  worker.onerror = (): void => {
    // The worker died (e.g. the wasm instance trapped); fail everything queued
    // and drop the worker so the next attempt builds a fresh one.
    for (const entry of pendingDecodes.values()) {
      entry.reject(new Error('APE 解码线程异常，请重试'));
    }
    pendingDecodes.clear();
    worker?.terminate();
    worker = null;
  };

  return worker;
}

/** Decodes `source` on the worker, or inline when workers are unavailable. */
function requestDecode(source: string): Promise<ArrayBuffer> {
  const thread = ensureWorker();
  if (!thread) {
    return fetch(source)
      .then(async (response) => {
        if (!response.ok) throw new Error(`APE 下载失败（HTTP ${response.status}）`);
        const decoded = await decodeApeToWav(new Uint8Array(await response.arrayBuffer()));
        return decoded.wav;
      });
  }

  return new Promise<ArrayBuffer>((resolve, reject) => {
    const id = nextJobId++;
    pendingDecodes.set(id, { resolve, reject });
    const job: ApeWorkerJob = { id, source };
    try {
      thread.postMessage(job);
    } catch (error) {
      pendingDecodes.delete(id);
      reject(error instanceof Error ? error : new Error(String(error)));
    }
  });
}

/** Stores a decoded URL, evicting and revoking the oldest entries. */
function remember(mid: string, url: string): void {
  const previous = blobUrls.get(mid);
  if (previous) URL.revokeObjectURL(previous);
  blobUrls.set(mid, url);

  while (blobUrls.size > CACHE_LIMIT) {
    const oldest = blobUrls.keys().next().value as string | undefined;
    if (oldest === undefined || oldest === mid) break;
    const stale = blobUrls.get(oldest);
    blobUrls.delete(oldest);
    if (stale) URL.revokeObjectURL(stale);
  }
}

/** Same-origin route the Go media endpoint serves APE streams from. */
const APE_MEDIA_PREFIX = '/media/ape/';

/**
 * Returns a playable URL for the lossless stream of a song.
 *
 * `source` comes from the `qq_music_ape` command and is either:
 *
 * - `/media/ape/<mid>` — the backend believes the stream is Monkey's Audio, or
 * - an absolute URL — QQ publishes no APE for the song, so the backend already
 *   resolved the best lossless file (FLAC) that the browser can play directly.
 *
 * Monkey's Audio is the only case that needs the wasm decoder. The media
 * endpoint sniffs the real container, so if the CDN ends up serving FLAC from an
 * `A000….ape` URL, that is detected here and streamed without decoding.
 */
export async function apeAudioUrl(mid: string, source: string): Promise<string> {
  if (!source.startsWith(APE_MEDIA_PREFIX)) return source;

  const cached = blobUrls.get(mid);
  if (cached) return cached;

  const running = inflight.get(mid);
  if (running) return running;

  const job = (async () => {
    try {
      if ((await probeContainerType(source)) !== 'ape') {
        // Already browser-playable: let <audio> stream it straight from the
        // endpoint instead of decoding ~40 MB of PCM.
        return source;
      }
      const wav = await requestDecode(source);
      const url = URL.createObjectURL(new Blob([wav], { type: 'audio/wav' }));
      remember(mid, url);
      return url;
    } finally {
      inflight.delete(mid);
    }
  })();

  inflight.set(mid, job);
  return job;
}

/** Asks the media endpoint what container it is holding. */
async function probeContainerType(source: string): Promise<string> {
  const response = await fetch(source, { method: 'HEAD' });
  if (!response.ok) {
    throw new Error(`无损音源不可用（HTTP ${response.status}）`);
  }
  const container = response.headers.get('x-modo-container');
  if (container) return container.toLowerCase();
  const contentType = (response.headers.get('content-type') ?? '').toLowerCase();
  return contentType.includes('audio/x-ape') ? 'ape' : contentType;
}

/** Releases a cached blob URL (unused today, kept for callers that clean up). */
export function releaseApeAudio(mid: string): void {
  const url = blobUrls.get(mid);
  if (!url) return;
  blobUrls.delete(mid);
  URL.revokeObjectURL(url);
}
