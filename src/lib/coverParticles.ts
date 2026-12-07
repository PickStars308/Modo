export const COVER_GRID = 192;
const STRIDE = 9;
const COVER_SCALE = .92;
export const COVER_PERSPECTIVE = .44;
export const COVER_RENDER_SCALE = 1.65;

export interface ParticlePose {
  pitch: number;
  yaw: number;
  phase: number;
  amplitude: number;
}

export function sampleCoverParticles(image: HTMLImageElement): Float32Array | undefined {
  const scratch = document.createElement('canvas');
  scratch.width = scratch.height = COVER_GRID;
  const ink = scratch.getContext('2d', { willReadFrequently: true });
  const side = Math.min(image.naturalWidth, image.naturalHeight);
  if (!ink || !side) return;
  ink.drawImage(image, (image.naturalWidth - side) / 2, (image.naturalHeight - side) / 2,
    side, side, 0, 0, COVER_GRID, COVER_GRID);
  const rgba = ink.getImageData(0, 0, COVER_GRID, COVER_GRID).data;
  const points = new Float32Array(COVER_GRID * COVER_GRID * STRIDE);
  const cornerRadius = COVER_GRID * .073;
  for (let index = 0; index < COVER_GRID * COVER_GRID; index += 1) {
    const offset = index * STRIDE;
    const pixel = index * 4;
    const column = index % COVER_GRID + .5;
    const row = Math.floor(index / COVER_GRID) + .5;
    const edgeX = Math.max(0, cornerRadius - Math.min(column, COVER_GRID - column));
    const edgeY = Math.max(0, cornerRadius - Math.min(row, COVER_GRID - row));
    const cornerAlpha = Math.max(0, Math.min(1, cornerRadius + .5 - Math.hypot(edgeX, edgeY)));
    let seed = index + 1;
    seed = Math.imul(seed ^ (seed >>> 16), 0x7feb352d);
    seed = Math.imul(seed ^ (seed >>> 15), 0x846ca68b);
    seed = (seed ^ (seed >>> 16)) >>> 0;
    points[offset] = (column / COVER_GRID * 2 - 1) * COVER_SCALE;
    points[offset + 1] = (1 - row / COVER_GRID * 2) * COVER_SCALE;
    points[offset + 2] = rgba[pixel] / 255;
    points[offset + 3] = rgba[pixel + 1] / 255;
    points[offset + 4] = rgba[pixel + 2] / 255;
    points[offset + 5] = rgba[pixel + 3] / 255 * cornerAlpha;
    points[offset + 6] = (seed & 0xffff) / 65536 * Math.PI * 2;
    points[offset + 7] = .55 + (seed >>> 24) % 9 * .13;
    points[offset + 8] = .5 + ((seed >>> 16) & 0xff) / 255 * .65;
  }
  return points;
}

export interface CoverParticleRenderer {
  upload(points: Float32Array | undefined): void;
  draw(pose: ParticlePose): void;
  dispose(): void;
}

const vertexSource = `
  attribute vec2 a_position;
  attribute vec4 a_color;
  attribute vec3 a_motion;
  uniform vec2 u_rotation;
  uniform vec2 u_audio;
  uniform float u_diameter;
  varying vec4 v_color;
  void main() {
    float z = sin(u_audio.x * a_motion.y + a_motion.x) * u_audio.y * a_motion.z;
    float cy = cos(u_rotation.y);
    float sy = sin(u_rotation.y);
    float cx = cos(u_rotation.x);
    float sx = sin(u_rotation.x);
    float x = a_position.x * cy + z * sy;
    float yawDepth = z * cy - a_position.x * sy;
    float y = a_position.y * cx - yawDepth * sx;
    float depth = a_position.y * sx + yawDepth * cx;
    float w = 1.0 - depth * ${COVER_PERSPECTIVE};
    gl_Position = vec4(x / ${COVER_RENDER_SCALE}, y / ${COVER_RENDER_SCALE}, 0.0, w);
    gl_PointSize = max(1.0, u_diameter / w);
    v_color = a_color;
  }
`;

const fragmentSource = `
  precision mediump float;
  varying vec4 v_color;
  void main() {
    float distanceToCenter = length(gl_PointCoord - vec2(0.5));
    float edge = 1.0 - smoothstep(0.33, 0.5, distanceToCenter);
    gl_FragColor = vec4(v_color.rgb, v_color.a * edge);
  }
`;

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (gl.getShaderParameter(shader, gl.COMPILE_STATUS)) return shader;
  gl.deleteShader(shader);
  return null;
}

export function createCoverParticleRenderer(canvas: HTMLCanvasElement): CoverParticleRenderer | undefined {
  const gl = canvas.getContext('webgl', { antialias: false });
  if (!gl) return;
  const vertex = compile(gl, gl.VERTEX_SHADER, vertexSource);
  const fragment = compile(gl, gl.FRAGMENT_SHADER, fragmentSource);
  const program = gl.createProgram();
  if (!vertex || !fragment || !program) {
    if (vertex) gl.deleteShader(vertex);
    if (fragment) gl.deleteShader(fragment);
    if (program) gl.deleteProgram(program);
    return;
  }
  gl.attachShader(program, vertex);
  gl.attachShader(program, fragment);
  gl.linkProgram(program);
  gl.deleteShader(vertex);
  gl.deleteShader(fragment);
  const buffer = gl.createBuffer();
  if (!gl.getProgramParameter(program, gl.LINK_STATUS) || !buffer) {
    if (buffer) gl.deleteBuffer(buffer);
    gl.deleteProgram(program);
    return;
  }
  const rotation = gl.getUniformLocation(program, 'u_rotation');
  const audio = gl.getUniformLocation(program, 'u_audio');
  const diameter = gl.getUniformLocation(program, 'u_diameter');
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  const attributes = [
    { name: 'a_position', size: 2, offset: 0 },
    { name: 'a_color', size: 4, offset: 2 },
    { name: 'a_motion', size: 3, offset: 6 },
  ];
  for (const { name, size, offset } of attributes) {
    const location = gl.getAttribLocation(program, name);
    gl.enableVertexAttribArray(location);
    gl.vertexAttribPointer(location, size, gl.FLOAT, false, STRIDE * 4, offset * 4);
  }
  gl.clearColor(0, 0, 0, 0);
  gl.enable(gl.BLEND);
  gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

  let count = 0;
  return {
    upload(points) {
      count = points ? points.length / STRIDE : 0;
      if (points) gl.bufferData(gl.ARRAY_BUFFER, points, gl.STATIC_DRAW);
    },
    draw(pose) {
      gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
      gl.clear(gl.COLOR_BUFFER_BIT);
      if (!count) return;
      gl.uniform2f(rotation, pose.pitch, pose.yaw);
      gl.uniform2f(audio, pose.phase, pose.amplitude);
      gl.uniform1f(diameter, Math.max(1, gl.drawingBufferWidth / (COVER_GRID * COVER_RENDER_SCALE) * 1.06));
      gl.drawArrays(gl.POINTS, 0, count);
    },
    dispose() {
      gl.deleteBuffer(buffer);
      gl.deleteProgram(program);
    },
  };
}

export function createCoverParticleFallback(canvas: HTMLCanvasElement): CoverParticleRenderer | undefined {
  const ink = canvas.getContext('2d');
  if (!ink) return;
  let points: Float32Array | undefined;
  const buckets = new Map<number, { color: string; indices: number[] }>();
  return {
    upload(data) {
      points = data;
      buckets.clear();
      if (!data) return;
      for (let y = 0; y < COVER_GRID; y += 2) {
        for (let x = 0; x < COVER_GRID; x += 2) {
          const offset = (y * COVER_GRID + x) * STRIDE;
          const red = Math.round(data[offset + 2] * 7);
          const green = Math.round(data[offset + 3] * 7);
          const blue = Math.round(data[offset + 4] * 7);
          const key = (red << 6) | (green << 3) | blue;
          let bucket = buckets.get(key);
          if (!bucket) {
            bucket = { color: `rgb(${red * 255 / 7},${green * 255 / 7},${blue * 255 / 7})`, indices: [] };
            buckets.set(key, bucket);
          }
          if (data[offset + 5] > .15) bucket.indices.push(offset);
        }
      }
    },
    draw({ pitch, yaw, phase, amplitude }) {
      const size = canvas.width;
      ink.clearRect(0, 0, size, size);
      if (!points || !size) return;
      const center = size * .5;
      const projection = center / COVER_RENDER_SCALE;
      const cy = Math.cos(yaw);
      const sy = Math.sin(yaw);
      const cx = Math.cos(pitch);
      const sx = Math.sin(pitch);
      const radius = Math.max(.65, size / (COVER_GRID * COVER_RENDER_SCALE) * .86);
      for (const { color, indices } of buckets.values()) {
        const path = new Path2D();
        for (const index of indices) {
          const x = points[index];
          const y = points[index + 1];
          const z = Math.sin(phase * points[index + 7] + points[index + 6]) * amplitude * points[index + 8];
          const yawDepth = z * cy - x * sy;
          const w = 1 - (y * sx + yawDepth * cx) * COVER_PERSPECTIVE;
          const px = center + (x * cy + z * sy) * projection / w;
          const py = center - (y * cx - yawDepth * sx) * projection / w;
          const r = radius / w;
          path.moveTo(px + r, py);
          path.arc(px, py, r, 0, Math.PI * 2);
        }
        ink.fillStyle = color;
        ink.fill(path);
      }
    },
    dispose() {
      buckets.clear();
      points = undefined;
    },
  };
}
