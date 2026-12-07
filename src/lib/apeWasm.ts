// Monkey's Audio decoding inside the webview.
//
// The original Tauri build decoded QQ Music's lossless APE tier natively with
// the `oxideav-ape` Rust crate. The Wails port has no native decoder and stays
// cgo-free, so the same crate is compiled to WebAssembly (`wasm/ape`) and driven
// from here — the decoded samples are identical to the previous build.
//
// This module is intentionally DOM-free: it runs inside the decode worker as
// well as on the main thread.

/** Exports produced by `wasm/ape/src/lib.rs`. */
interface ApeWasmExports {
  memory: WebAssembly.Memory;
  modo_abi_version(): number;
  modo_alloc(length: number): number;
  modo_dealloc(pointer: number, length: number): void;
  modo_decode(pointer: number, length: number): number;
  modo_sample_rate(): number;
  modo_channels(): number;
  modo_bits(): number;
  modo_pcm_ptr(): number;
  modo_pcm_len(): number;
  modo_error_ptr(): number;
  modo_error_len(): number;
  modo_reset(): void;
}

/** Kept in sync with `ABI_VERSION` in the Rust wrapper. */
const ABI_VERSION = 1;

/** Served from `frontend/public/ape` (Vite copies it into the bundle). */
const WASM_URL = '/ape/modo-ape.wasm';

/** WAV header size written before the PCM payload. */
const WAV_HEADER_BYTES = 44;

/** Byte layout of a canonical 44-byte PCM WAV header. */
const enum WavField {
  Riff = 0,
  RiffSize = 4,
  Wave = 8,
  Fmt = 12,
  FmtSize = 16,
  AudioFormat = 20,
  Channels = 22,
  SampleRate = 24,
  ByteRate = 28,
  BlockAlign = 32,
  BitsPerSample = 34,
  Data = 36,
  DataSize = 40,
}

let modulePromise: Promise<ApeWasmExports> | null = null;

/** Loads (once) and returns the wasm decoder instance. */
export async function loadApeDecoder(): Promise<ApeWasmExports> {
  if (!modulePromise) {
    modulePromise = (async () => {
      const response = await fetch(WASM_URL);
      if (!response.ok) {
        throw new Error(`APE 解码器加载失败（HTTP ${response.status}）`);
      }
      const bytes = await response.arrayBuffer();
      const { instance } = await WebAssembly.instantiate(bytes, {});
      const api = instance.exports as unknown as ApeWasmExports;
      if (typeof api.modo_abi_version !== 'function' || api.modo_abi_version() !== ABI_VERSION) {
        throw new Error('APE 解码器版本不匹配，请重新运行 tools/build-ape-wasm.ps1');
      }
      return api;
    })().catch((error: unknown) => {
      // Allow a later attempt (e.g. after a rebuild) to retry the load.
      modulePromise = null;
      throw error;
    });
  }
  return modulePromise;
}

/** Decoded audio ready to be wrapped in a Blob. */
export interface DecodedApe {
  sampleRate: number;
  channels: number;
  bits: number;
  /** Complete RIFF/WAVE file. */
  wav: ArrayBuffer;
}

/** Reads a UTF-8 string out of the wasm instance's last error. */
function readError(api: ApeWasmExports): string {
  const pointer = api.modo_error_ptr();
  const length = api.modo_error_len();
  if (!pointer || length === 0) return 'APE 解码失败';
  const bytes = new Uint8Array(api.memory.buffer, pointer, length);
  return new TextDecoder().decode(bytes);
}

/** Writes the canonical 44-byte PCM WAV header. */
function writeWavHeader(
  view: DataView,
  sampleRate: number,
  channels: number,
  bits: number,
  dataLength: number,
): void {
  const blockAlign = channels * (bits / 8);
  const byteRate = sampleRate * blockAlign;
  const ascii = (offset: number, text: string): void => {
    for (let index = 0; index < text.length; index += 1) {
      view.setUint8(offset + index, text.charCodeAt(index));
    }
  };

  ascii(WavField.Riff, 'RIFF');
  view.setUint32(WavField.RiffSize, 36 + dataLength, true);
  ascii(WavField.Wave, 'WAVE');
  ascii(WavField.Fmt, 'fmt ');
  view.setUint32(WavField.FmtSize, 16, true);
  view.setUint16(WavField.AudioFormat, 1, true); // PCM
  view.setUint16(WavField.Channels, channels, true);
  view.setUint32(WavField.SampleRate, sampleRate, true);
  view.setUint32(WavField.ByteRate, byteRate, true);
  view.setUint16(WavField.BlockAlign, blockAlign, true);
  view.setUint16(WavField.BitsPerSample, bits, true);
  ascii(WavField.Data, 'data');
  view.setUint32(WavField.DataSize, dataLength, true);
}

/**
 * Decodes a complete APE file into a WAV buffer.
 *
 * A four-minute stereo track takes roughly two seconds and produces a ~40 MB
 * WAV, so callers should run this off the main thread (see
 * `src/workers/apeWorker.ts`).
 */
export async function decodeApeToWav(bytes: Uint8Array): Promise<DecodedApe> {
  const api = await loadApeDecoder();

  const input = api.modo_alloc(bytes.length);
  if (!input) throw new Error('APE 解码器内存分配失败');
  new Uint8Array(api.memory.buffer, input, bytes.length).set(bytes);

  let status: number;
  try {
    status = api.modo_decode(input, bytes.length);
  } finally {
    api.modo_dealloc(input, bytes.length);
  }

  if (status !== 0) {
    const message = readError(api);
    api.modo_reset();
    throw new Error(message);
  }

  const sampleRate = api.modo_sample_rate();
  const channels = api.modo_channels();
  const bits = api.modo_bits();
  const pcmLength = api.modo_pcm_len();
  if (pcmLength === 0 || sampleRate === 0 || channels === 0) {
    api.modo_reset();
    throw new Error('APE 解码结果为空');
  }

  const wav = new ArrayBuffer(WAV_HEADER_BYTES + pcmLength);
  const view = new Uint8Array(wav);
  writeWavHeader(new DataView(wav), sampleRate, channels, bits, pcmLength);
  // The wasm buffer may have grown during decode, so build this view only now.
  view.set(new Uint8Array(api.memory.buffer, api.modo_pcm_ptr(), pcmLength), WAV_HEADER_BYTES);

  api.modo_reset();

  return { sampleRate, channels, bits, wav };
}
