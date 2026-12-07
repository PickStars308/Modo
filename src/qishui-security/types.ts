export interface NativeResponse { status: number; body: string }
export interface Identity { computerName: string; params: Record<string, string>; portrait: string }
export interface Decision {
  error_code?: number;
  token?: string;
  qrcode_index_url?: string;
  description?: string;
  status?: string | number;
  session_cookie?: string;
  verify_portrait_id?: string;
  biz_params?: Record<string, string> | string;
  data?: unknown;
  [key: string]: unknown;
}
export interface Envelope { message?: string; data?: Decision }
export interface PassportRequest { method: string; url: string; headers: Record<string, string>; body?: string | null; timeout?: number }
declare global {
  interface Window {
    modoHost: (method: string, args: unknown) => Promise<NativeResponse>;
    modoQr: () => Promise<unknown>;
    modoCheck: () => Promise<unknown>;
    bdms?: { init?: (options: unknown) => void };
    _SdkGlueInit: (options: unknown) => void;
    __qishuiBrowserInfo: () => Promise<{ encrypted: string }>;
    __qishuiRequest: (request: PassportRequest) => Promise<NativeResponse>;
    __qishuiCancelSecondVerify: () => void;
    __qishuiSecondVerify: (decision: Decision, options: { generalParams: Record<string, string> }) => Promise<{ status: boolean; message?: string }>;
    ucWebSecondVerify?: (options: Record<string, unknown>) => void;
  }
  interface XMLHttpRequest { modoRequest?: PassportRequest; modoError?: string }
}
