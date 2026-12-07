// Web worker that downloads and decodes APE streams off the main thread.
//
// A four-minute lossless track costs ~2 s of `wasm` decode plus ~40 MB of PCM,
// which would visibly freeze the player if it ran on the UI thread. The worker
// fetches the bytes from the Go media endpoint, decodes them, assembles a WAV
// and transfers the buffer back with zero copy.
import { decodeApeToWav } from '../lib/apeWasm';

/** Request sent to the worker. */
export interface ApeWorkerJob {
  id: number;
  /** Same-origin URL of the APE stream, e.g. `/media/ape/<mid>`. */
  source: string;
}

/** Successful reply: a complete WAV file. */
export interface ApeWorkerSuccess {
  id: number;
  ok: true;
  wav: ArrayBuffer;
  sampleRate: number;
  channels: number;
  bits: number;
}

/** Failed reply, carrying a user-facing message. */
export interface ApeWorkerFailure {
  id: number;
  ok: false;
  error: string;
}

export type ApeWorkerReply = ApeWorkerSuccess | ApeWorkerFailure;

/**
 * Minimal typing for the worker global.
 *
 * Declaring `DedicatedWorkerGlobalScope` would require the `WebWorker` lib, which
 * conflicts with the `DOM` lib the rest of the app is compiled against.
 */
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<ApeWorkerJob>) => void) | null;
  postMessage(message: ApeWorkerReply, transfer?: Transferable[]): void;
};

/** Normalises an unknown thrown value into a message. */
function reason(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  return String(error ?? '未知错误');
}

scope.onmessage = (event: MessageEvent<ApeWorkerJob>): void => {
  void run(event.data);
};

/** Handles one decode job. */
async function run(job: ApeWorkerJob): Promise<void> {
  try {
    const response = await fetch(job.source);
    if (!response.ok) {
      throw new Error(`APE 下载失败（HTTP ${response.status}）`);
    }
    const bytes = new Uint8Array(await response.arrayBuffer());
    const decoded = await decodeApeToWav(bytes);
    const reply: ApeWorkerSuccess = {
      id: job.id,
      ok: true,
      wav: decoded.wav,
      sampleRate: decoded.sampleRate,
      channels: decoded.channels,
      bits: decoded.bits,
    };
    // Transfer ownership so the 40 MB buffer is not copied.
    scope.postMessage(reply, [decoded.wav]);
  } catch (error) {
    const reply: ApeWorkerFailure = { id: job.id, ok: false, error: reason(error) };
    scope.postMessage(reply);
  }
}
