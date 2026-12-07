export interface QqEvent {
  type: string | null;
  payload: Record<string, unknown> | null;
}

export interface QqConnection {
  close: () => void;
}

const HOST = 'wss://mu.y.qq.com';

function varint(value: number): number[] {
  const bytes: number[] = [];
  let rest = value;
  do {
    let digit = rest % 128;
    rest = Math.floor(rest / 128);
    if (rest > 0) digit |= 0x80;
    bytes.push(digit);
  } while (rest > 0);
  return bytes;
}

function concat(parts: Uint8Array[]): Uint8Array {
  const total = parts.reduce((sum, part) => sum + part.length, 0);
  const out = new Uint8Array(total);
  let offset = 0;
  for (const part of parts) {
    out.set(part, offset);
    offset += part.length;
  }
  return out;
}

function utf8(value: string): Uint8Array {
  const data = new TextEncoder().encode(value);
  return concat([Uint8Array.from([data.length >> 8, data.length & 0xff]), data]);
}

function properties(authMethod: string | null, list: Array<[string, string]>): Uint8Array {
  const chunks: Uint8Array[] = [];
  if (authMethod) chunks.push(concat([Uint8Array.from([0x15]), utf8(authMethod)]));
  for (const [key, value] of list) {
    chunks.push(concat([Uint8Array.from([0x26]), utf8(key), utf8(value)]));
  }
  const body = concat(chunks);
  return concat([Uint8Array.from(varint(body.length)), body]);
}

function packet(header: number, body: Uint8Array): Uint8Array {
  return concat([Uint8Array.from([header]), Uint8Array.from(varint(body.length)), body]);
}

function connectPacket(clientId: string, qrcodeId: string): Uint8Array {
  return packet(
    0x10,
    concat([
      utf8('MQTT'),
      Uint8Array.from([0x05, 0x02, 0x00, 0x2d]),
      properties('pass', [
        ['tmeAppID', 'qqmusic'],
        ['business', 'management'],
        ['hashTag', qrcodeId],
        ['clientTag', 'management.user'],
        ['userID', qrcodeId],
      ]),
      utf8(clientId),
    ]),
  );
}

function subscribePacket(qrcodeId: string): Uint8Array {
  return packet(
    0x82,
    concat([
      Uint8Array.from([0x00, 0x01]),
      properties(null, [
        ['authorization', 'tmelogin'],
        ['pubsub', 'unicast'],
      ]),
      utf8(`management.qrcode_login/${qrcodeId}`),
      Uint8Array.from([0x00]),
    ]),
  );
}

function readVarint(bytes: Uint8Array, offset: number): { value: number; bytes: number } | null {
  let value = 0;
  let multiplier = 1;
  for (let index = 0; index < 4; index += 1) {
    if (offset + index >= bytes.length) return null;
    const digit = bytes[offset + index];
    value += (digit & 0x7f) * multiplier;
    if ((digit & 0x80) === 0) return { value, bytes: index + 1 };
    multiplier *= 128;
  }
  return null;
}

function readUtf8(bytes: Uint8Array, offset: number): { value: string; next: number } {
  const length = (bytes[offset] << 8) | bytes[offset + 1];
  const start = offset + 2;
  return {
    value: new TextDecoder().decode(bytes.subarray(start, start + length)),
    next: start + length,
  };
}

function skipProperty(bytes: Uint8Array, offset: number, id: number): number {
  if ([0x03, 0x08, 0x12, 0x15, 0x1a, 0x1c, 0x1f].includes(id)) return readUtf8(bytes, offset).next;
  if ([0x13, 0x21, 0x22, 0x23].includes(id)) return offset + 2;
  if ([0x02, 0x11, 0x18, 0x27].includes(id)) return offset + 4;
  if ([0x01, 0x17, 0x19, 0x24, 0x25, 0x28, 0x29, 0x2a].includes(id)) return offset + 1;
  if ([0x09, 0x16].includes(id)) return offset + 2 + ((bytes[offset] << 8) | bytes[offset + 1]);
  if (id === 0x0b) {
    const size = readVarint(bytes, offset);
    return size ? offset + size.bytes : bytes.length;
  }
  return bytes.length;
}

function parseProperties(bytes: Uint8Array, offset: number): { user: Record<string, string>; next: number; serverReference?: string } {
  const length = readVarint(bytes, offset);
  if (!length) return { user: {}, next: offset };
  let cursor = offset + length.bytes;
  const end = cursor + length.value;
  const user: Record<string, string> = {};
  let serverReference: string | undefined;
  while (cursor < end) {
    const id = bytes[cursor];
    cursor += 1;
    if (id === 0x26) {
      const key = readUtf8(bytes, cursor);
      const value = readUtf8(bytes, key.next);
      user[key.value] = value.value;
      cursor = value.next;
    } else if (id === 0x1c) {
      const reference = readUtf8(bytes, cursor);
      serverReference = reference.value;
      cursor = reference.next;
    } else {
      cursor = skipProperty(bytes, cursor, id);
    }
  }
  return { user, next: end, serverReference };
}

function parsePublish(bytes: Uint8Array): QqEvent {
  const remaining = readVarint(bytes, 1);
  if (!remaining) return { type: null, payload: null };
  let cursor = 1 + remaining.bytes;
  cursor = readUtf8(bytes, cursor).next;
  if (((bytes[0] >> 1) & 0x03) > 0) cursor += 2;
  const parsed = parseProperties(bytes, cursor);
  const raw = new TextDecoder().decode(bytes.subarray(parsed.next));
  try {
    return { type: parsed.user.type ?? null, payload: raw ? JSON.parse(raw) : null };
  } catch {
    return { type: parsed.user.type ?? null, payload: null };
  }
}

class QqRedirect extends Error {
  constructor(readonly reference: string) {
    super('QQ音乐正在切换连接节点');
  }
}

function abortError(): Error {
  return new DOMException('连接已取消', 'AbortError');
}

export async function connectQqQr(
  qrcodeId: string,
  onEvent: (event: QqEvent) => void,
  signal?: AbortSignal,
): Promise<QqConnection> {
  let path = '/ws/handshake';
  let redirects = 0;
  let retries = 0;
  while (!signal?.aborted) {
    try {
      return await connectAttempt(path, qrcodeId, onEvent, signal);
    } catch (error) {
      if (signal?.aborted) throw abortError();
      if (error instanceof QqRedirect) {
        if (redirects++ >= 3) throw new Error('QQ音乐节点跳转次数过多，请重新连接');
        const parts = (path.endsWith('/') ? path.slice(0, -1) : path).split('/');
        const reference = encodeURIComponent(error.reference).replace(/%3A/gi, ':');
        if (parts[parts.length - 1].includes(':')) parts[parts.length - 1] = reference;
        else parts.push(reference);
        path = parts.join('/');
        continue;
      }
      if (retries++ >= 2) throw error;
      await new Promise<void>((resolve, reject) => {
        const cancel = () => {
          window.clearTimeout(timer);
          reject(abortError());
        };
        const timer = window.setTimeout(() => {
          signal?.removeEventListener('abort', cancel);
          resolve();
        }, retries * 1000);
        signal?.addEventListener('abort', cancel, { once: true });
      });
    }
  }
  throw abortError();
}

function connectAttempt(
  path: string,
  qrcodeId: string,
  onEvent: (event: QqEvent) => void,
  signal?: AbortSignal,
): Promise<QqConnection> {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) { reject(abortError()); return; }
    const socket = new WebSocket(`${HOST}${path}`, 'mqtt');
    socket.binaryType = 'arraybuffer';
    let buffered: Uint8Array = new Uint8Array(0);
    let ready = false;
    let finished = false;
    let closed = false;
    let ping: number | undefined;
    const close = (): void => {
      closed = true;
      window.clearTimeout(timer);
      window.clearInterval(ping);
      signal?.removeEventListener('abort', cancel);
      socket.close();
    };
    const fail = (error: Error): void => {
      if (!finished) {
        finished = true;
        reject(error);
      }
      close();
    };
    const cancel = (): void => fail(abortError());
    const timer = window.setTimeout(() => {
      if (!finished) {
        fail(new Error('QQ音乐 连接超时'));
      }
    }, 20000);
    signal?.addEventListener('abort', cancel, { once: true });

    const send = (data: Uint8Array): void => {
      socket.send(new Uint8Array(data).buffer);
    };

    const handlePacket = (packetBytes: Uint8Array): void => {
      const type = packetBytes[0] >> 4;
      if (type === 2) {
        const remaining = readVarint(packetBytes, 1);
        if (!remaining) return;
        const reason = packetBytes[1 + remaining.bytes + 1] ?? 0x80;
        if (reason !== 0) {
          const reference = parseProperties(packetBytes, 1 + remaining.bytes + 2).serverReference;
          fail((reason === 0x9c || reason === 0x9d) && reference
            ? new QqRedirect(reference)
            : new Error(`QQ音乐 连接被拒绝（0x${reason.toString(16)}）`));
          return;
        }
        send(subscribePacket(qrcodeId));
        return;
      }
      if (type === 9) {
        const reason = packetBytes[packetBytes.length - 1] ?? 0x80;
        if (reason >= 0x80) {
          fail(new Error(`QQ音乐 订阅被拒绝（0x${reason.toString(16)}）`));
          return;
        }
        ready = true;
        finished = true;
        window.clearTimeout(timer);
        ping = window.setInterval(() => {
          try {
            send(Uint8Array.from([0xc0, 0x00]));
          } catch {
            window.clearInterval(ping);
          }
        }, 30000);
        resolve({ close });
        return;
      }
      if (type === 3 && ready) {
        onEvent(parsePublish(packetBytes));
      }
    };

    socket.onopen = () => {
      if (closed) return;
      send(connectPacket(`${Date.now()}${Math.floor(Math.random() * 9000 + 1000)}`, qrcodeId));
    };
    socket.onmessage = (event) => {
      if (closed) return;
      const incoming = new Uint8Array(event.data as ArrayBuffer);
      const merged = concat([buffered, incoming]);
      let cursor = 0;
      while (cursor < merged.length) {
        const remaining = readVarint(merged, cursor + 1);
        if (!remaining) break;
        const end = cursor + 1 + remaining.bytes + remaining.value;
        if (end > merged.length) break;
        handlePacket(merged.subarray(cursor, end));
        if (closed) return;
        cursor = end;
      }
      buffered = merged.subarray(cursor);
    };
    socket.onerror = () => {
      if (ready && !closed) {
        close();
        onEvent({ type: 'connectionLost', payload: null });
        return;
      }
      fail(new Error('QQ音乐 连接失败'));
    };
    socket.onclose = () => {
      window.clearInterval(ping);
      signal?.removeEventListener('abort', cancel);
      if (!finished) {
        finished = true;
        window.clearTimeout(timer);
        reject(new Error('QQ音乐 连接已断开'));
      }
      if (ready && !closed) onEvent({ type: 'connectionLost', payload: null });
    };
  });
}
