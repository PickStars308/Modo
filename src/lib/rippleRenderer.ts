interface Cell { x: number; z: number; radius: number; noise: number }
interface Ring { x: number; z: number; radius: number; strength: number; rain?: boolean }
interface Scene {
  width: number; height: number; focal: number; cameraDepth: number; cameraHeight: number;
  horizonY: number; projectedCenterY: number; cosine: number; sine: number;
  tileWidth: number; heightScale: number; time: number; motion: number;
  treble: number; bass: number; high: number; palette: [number, number, number][];
  rings: Ring[];
}

const vertexSource = `#version 300 es
layout(location=0) in vec4 vertex;
layout(location=1) in vec4 tile;
uniform vec4 viewport, camera, geometry, energy;
uniform vec2 rotation;
uniform vec3 primary, secondary;
uniform vec4 rings[12];
uniform int ringCount;
out vec3 color;

void main() {
  float noise = abs(tile.z);
  float edgeFade = clamp((12.5 - tile.w) / .9, 0., 1.);
  float crest = 0.;
  float rainCrest = 0.;
  for (int i = 0; i < ringCount; i++) {
    vec4 ring = rings[i];
    float edge = (distance(tile.xy, ring.xy) - ring.z) / .46;
    if (abs(edge) > 3.) continue;
    float response = exp(-edge * edge) * abs(ring.w);
    crest += response;
    if (ring.w < 0.) rainCrest += response;
  }
  crest = min(1.4, crest);
  float high = energy.x * exp(-tile.w * tile.w / 12.);
  float surface = energy.y * .10 + energy.z * noise * .08;
  float beat = crest * 1.65 + high * 1.85;
  float phase = geometry.z * (1.2 + noise * 1.7) + tile.z * 6.2831853;
  float idle = geometry.w * (1. + sin(phase)) * .32 / (1. + beat * 2.);
  float lift = min(2.4, beat + surface + idle);
  float elevation = geometry.y * (.35 * (1. + noise * .5) + lift) * edgeFade * vertex.z;
  float fade = max(.55, 1. - tile.y / 65.) * edgeFade;
  float shade = min(250., (38. + noise * 24. + crest * 180. + high * 150. + surface * 160.) * fade);
  vec3 ink = mix(primary, secondary, min(1., .12 + noise * .22 + crest + high));
  float peak = max(40., max(ink.r, max(ink.g, ink.b)));
  color = mix(ink / peak * shade / 255., vec3(1.), min(1., rainCrest * 2.4)) * vertex.w;

  vec2 point = tile.xy + vertex.xy * geometry.x - vec2(0., 13.);
  float x = dot(point, rotation);
  float z = 13. + dot(point, vec2(-rotation.y, rotation.x));
  float depth = camera.x + z * .90;
  float scale = viewport.z / depth;
  float groundY = camera.z + (camera.y - z * .41) * scale;
  float y = camera.w + (groundY - camera.w) * .84 - elevation * scale;
  gl_Position = vec4(2. * x * viewport.z / viewport.x,
                     (1. - 2. * y / viewport.y) * depth, depth - 2., depth);
}
`;

const fragmentSource = `#version 300 es
precision mediump float;
in vec3 color;
out vec4 pixel;
void main() { pixel = vec4(color, 1.); }
`;

export function createRippleRenderer(canvas: HTMLCanvasElement) {
  const gl = canvas.getContext('webgl2', { alpha: true, depth: true, antialias: true });
  if (!gl) return null;

  const program = gl.createProgram();
  if (!program) return null;
  for (const [type, source] of [[gl.VERTEX_SHADER, vertexSource], [gl.FRAGMENT_SHADER, fragmentSource]] as const) {
    const shader = gl.createShader(type);
    if (!shader) return null;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
    gl.deleteShader(shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program);
    return null;
  }

  const points = [[0,0,1], [1,0,1], [1,1,1], [0,1,1], [0,0,0], [1,0,0], [1,1,0], [0,1,0]];
  const faces = [
    { corners: [0,1,2,3], light: 1 }, { corners: [5,4,7,6], light: .45 },
    { corners: [1,0,4,5], light: .69 }, { corners: [2,1,5,6], light: .57 },
    { corners: [3,2,6,7], light: .69 }, { corners: [0,3,7,4], light: .57 },
  ];
  const vertices = new Float32Array(faces.flatMap(({ corners, light }) =>
    [0,1,2,0,2,3].flatMap(index => [...points[corners[index]], light])));
  const mesh = gl.createBuffer();
  const instances = gl.createBuffer();
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  gl.bindBuffer(gl.ARRAY_BUFFER, mesh);
  gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 0, 0);
  gl.bindBuffer(gl.ARRAY_BUFFER, instances);
  gl.enableVertexAttribArray(1);
  gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 0, 0);
  gl.vertexAttribDivisor(1, 1);
  gl.enable(gl.DEPTH_TEST);
  gl.enable(gl.CULL_FACE);
  const uniform = (name: string) => gl.getUniformLocation(program, name);
  const viewport = uniform('viewport'), camera = uniform('camera'), geometry = uniform('geometry');
  const energy = uniform('energy'), rotation = uniform('rotation'), primary = uniform('primary');
  const secondary = uniform('secondary'), rings = uniform('rings[0]'), ringCount = uniform('ringCount');
  const ringData = new Float32Array(48);
  let lastCells: Cell[] | undefined;
  let pixelWidth = 0;
  let pixelHeight = 0;

  return {
    draw(scene: Scene, cells: Cell[], width: number, height: number) {
      if (gl.isContextLost()) return false;
      if (pixelWidth !== width || pixelHeight !== height) {
        canvas.width = pixelWidth = width;
        canvas.height = pixelHeight = height;
        gl.viewport(0, 0, width, height);
      }
      if (lastCells !== cells) {
        lastCells = cells;
        gl.bindBuffer(gl.ARRAY_BUFFER, instances);
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(cells.flatMap(
          cell => [cell.x, cell.z, cell.noise, cell.radius])), gl.STATIC_DRAW);
      }
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      gl.useProgram(program);
      gl.uniform4f(viewport, scene.width, scene.height, scene.focal, 0);
      gl.uniform4f(camera, scene.cameraDepth, scene.cameraHeight, scene.horizonY, scene.projectedCenterY);
      gl.uniform4f(geometry, scene.tileWidth, scene.heightScale, scene.time, scene.motion);
      gl.uniform4f(energy, scene.treble, scene.bass, scene.high, 0);
      gl.uniform2f(rotation, scene.cosine, scene.sine);
      gl.uniform3f(primary, ...scene.palette[0]);
      gl.uniform3f(secondary, ...scene.palette[1]);
      scene.rings.forEach((ring, index) => {
        const offset = index * 4;
        ringData[offset] = ring.x;
        ringData[offset + 1] = ring.z;
        ringData[offset + 2] = ring.radius;
        ringData[offset + 3] = ring.rain ? -ring.strength : ring.strength;
      });
      gl.uniform4fv(rings, ringData);
      gl.uniform1i(ringCount, scene.rings.length);
      gl.drawArraysInstanced(gl.TRIANGLES, 0, vertices.length / 4, cells.length);
      return true;
    },
    dispose() {
      gl.deleteVertexArray(vao);
      gl.deleteBuffer(mesh);
      gl.deleteBuffer(instances);
      gl.deleteProgram(program);
    },
  };
}
