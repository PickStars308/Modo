<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import LyricsFlightTheme from './LyricsFlightTheme.vue';
import { isMobile } from '../lib/platform';
import { isLowPowerDevice, themePixelRatio } from '../lib/themeAnimation';

defineProps<{
  active?: number;
  time?: number;
  lines?: { time: number; text: string }[];
  backgroundOnly?: boolean;
}>();

const emit = defineEmits<{ seek: [time: number] }>();
const canvas = ref<HTMLCanvasElement>();
let cameraLift = 0;
const shades = ['#674791', '#8665af', '#a283c7', '#bf9bdb', '#dec4ea'];
const leafShades = ['#304d3d', '#42634a', '#597451', '#759462', '#91a976'];
const bayCount = isMobile ? 10 : 13;
const clustersPerBay = isMobile ? 7 : 11;
const petalsPerCluster = isMobile ? 8 : 16;
const canopyRows = isMobile ? 5 : 8;
const canopyColumns = isMobile ? 12 : 24;
const bays = Array.from({ length: bayCount }, () => Array.from({ length: clustersPerBay }, (_, index) => ({
  position: (index + Math.random() * .8) / clustersPerBay,
  length: .055 + Math.random() * .13,
  phase: Math.random() * Math.PI * 2,
  leaves: Array.from({ length: isMobile ? 6 : 10 }, (_, leaf) => ({
    side: leaf % 2 === 0 ? -1 : 1,
    position: Math.floor(leaf / 2) * (isMobile ? .26 : .14) + Math.random() * .12,
    size: .09 + Math.random() * .13,
    color: ['#3e604c', '#597451', '#759462', '#91a976'][Math.floor(Math.random() * 4)],
  })),
  petals: Array.from({ length: petalsPerCluster }, (_, petal) => ({
    side: Math.random() - .5,
    position: (petal + Math.random()) / petalsPerCluster,
    shade: shades[Math.floor(Math.random() * shades.length)],
  })),
})));
const driftingPetals = Array.from({ length: isMobile ? 11 : 19 }, () => ({
  x: Math.random(), y: Math.random(), phase: Math.random() * Math.PI * 2, speed: .018 + Math.random() * .024,
}));
const canopy = bays.map(() => Array.from({ length: canopyRows * canopyColumns }, (_, index) => ({
  x: ((index % canopyColumns + Math.random()) / canopyColumns) * 2 - 1,
  depth: (Math.floor(index / canopyColumns) + Math.random()) / canopyRows,
  size: .035 + Math.random() * .048,
  angle: Math.random() * Math.PI * 2,
  color: leafShades[index % leafShades.length],
})));
type FlowerCluster = typeof bays[number][number];
const spriteSize = 120;
const spriteStem = 82;
let flowerAtlas: HTMLCanvasElement | undefined;
let canopyAtlas: HTMLCanvasElement | undefined;
let observer: ResizeObserver | undefined;
let frame = 0;
let lastDraw = -Infinity;
let startedAt: number | undefined;
const lightInterval = .44;
const sideLightStart = 5;
const sideLightEnd = 10.4;
const sceneRelightStart = 13.6;
const sceneRelightDuration = 4;
const sceneRelightEnd = sceneRelightStart + sceneRelightDuration;
const floorSeed = Math.random() * 1000;
let unlitScene: HTMLCanvasElement | undefined;
let backgroundGlow: CanvasGradient | undefined;
type LightWindow = { id: string; depth: number; points: { x: number; y: number }[]; opacity: number };
type SceneOccluder = { left: number; top: number; width: number; height: number } | { points: LightWindow['points'] };
let faultCycle = -1;
let faultTarget: string | undefined;
let faultDepth = -Infinity;

function appendCanopyLeaf(ctx: CanvasRenderingContext2D, x: number, y: number, size: number, angle: number): void {
  const endX = Math.cos(angle) * size;
  const endY = Math.sin(angle) * size;
  const curveX = -endY * .55;
  const curveY = endX * .55;
  ctx.moveTo(x - endX, y - endY);
  ctx.quadraticCurveTo(x + curveX, y + curveY, x + endX, y + endY);
  ctx.quadraticCurveTo(x - curveX, y - curveY, x - endX, y - endY);
}

function createCanopyAtlas(): HTMLCanvasElement | undefined {
  const atlas = document.createElement('canvas');
  atlas.width = 256;
  atlas.height = 64 * bayCount;
  const ctx = atlas.getContext('2d');
  if (!ctx) return;
  for (const [index, leaves] of canopy.entries()) {
    for (const color of leafShades) {
      ctx.fillStyle = color;
      ctx.beginPath();
      for (const leaf of leaves) {
        if (leaf.color !== color) continue;
        appendCanopyLeaf(ctx, 128 + leaf.x * 112, index * 64 + 12 + leaf.depth * 40,
          leaf.size * 130, leaf.angle);
      }
      ctx.fill();
    }
  }
  return atlas;
}

function createFlowerAtlas(): HTMLCanvasElement | undefined {
  const atlas = document.createElement('canvas');
  atlas.width = clustersPerBay * spriteSize;
  atlas.height = bayCount * spriteSize;
  const ctx = atlas.getContext('2d');
  if (!ctx) return;
  for (const [bay, clusters] of bays.entries()) {
    for (const [index, cluster] of clusters.entries()) {
      paintFlower(ctx, cluster, index * spriteSize + spriteSize / 2, bay * spriteSize + 20, spriteStem, 0, 1);
    }
  }
  return atlas;
}

function paintFlower(ctx: CanvasRenderingContext2D, cluster: FlowerCluster, x: number, top: number, length: number, sway: number, stemWidth: number): void {
  ctx.beginPath();
  ctx.moveTo(x, top);
  ctx.lineTo(x + sway, top + length);
  ctx.strokeStyle = '#51624e';
  ctx.lineWidth = stemWidth;
  ctx.stroke();
  for (const leaf of cluster.leaves) {
    const rootX = x + sway * leaf.position;
    const rootY = top + length * (leaf.position * .45 - .12);
    const size = length * leaf.size;
    const tipX = rootX + leaf.side * size * .84 + sway * .3;
    const tipY = rootY + size * 1.6;
    ctx.fillStyle = leaf.color;
    ctx.beginPath();
    ctx.moveTo(rootX, rootY);
    ctx.quadraticCurveTo(rootX + leaf.side * size * 1.25, rootY + size * .38, tipX, tipY);
    ctx.quadraticCurveTo(rootX - leaf.side * size * .42, rootY + size * .78, rootX, rootY);
    ctx.fill();
    if (!isMobile) {
      ctx.beginPath();
      ctx.moveTo(rootX, rootY);
      ctx.lineTo(tipX, tipY);
      ctx.strokeStyle = '#dce6ae55';
      ctx.lineWidth = Math.max(.35, size * .055);
      ctx.stroke();
    }
  }
  for (const petal of cluster.petals) {
    const taper = 1 - petal.position * .77;
    const radius = Math.max(.45, length * .124 * taper);
    ctx.fillStyle = petal.shade;
    ctx.beginPath();
    ctx.ellipse(x + petal.side * length * .38 * taper + sway * petal.position,
      top + length * petal.position, radius, radius * .56, petal.side, 0, Math.PI * 2);
    ctx.fill();
  }
}

function easedTravel(time: number, acceleration: number): number {
  return time - acceleration * (1 - Math.exp(-time / acceleration));
}

function cameraDepth(time: number): number {
  return easedTravel(time, 1.15) / lightInterval * 1.6;
}

function sceneRandom(index: number, salt: number): number {
  const value = Math.sin(floorSeed + index * 41.73 + salt) * 43758.5453;
  return value - Math.floor(value);
}

const baySpacing = 4.6;
const groundLevel = .54;

function perspectiveScale(camera: number, depth: number): number {
  return 1 / (1 + (depth - camera) * .17);
}

function floorProjection(camera: number, center: number, horizon: number, span: number, height: number) {
  return (lateral: number, depth: number) => {
    const scale = perspectiveScale(camera, depth);
    return { x: center + lateral * span * scale, y: horizon + height * (groundLevel - cameraLift) * scale };
  };
}

type FloorProjection = ReturnType<typeof floorProjection>;

function floorQuad(ctx: CanvasRenderingContext2D, project: FloorProjection, left: number, right: number, near: number, far: number) {
  const corners = [project(left, near), project(right, near), project(right, far), project(left, far)];
  ctx.beginPath();
  ctx.moveTo(corners[0].x, corners[0].y);
  for (const corner of corners.slice(1)) ctx.lineTo(corner.x, corner.y);
  ctx.closePath();
  return corners;
}

function drawPaving(ctx: CanvasRenderingContext2D, project: FloorProjection, first: number, last: number, lit: boolean): void {
  const colors = lit ? ['#e0c8b7', '#d6bbae', '#eacfc2', '#d1b7af'] : ['#49404d', '#443c49', '#4f4451', '#403945'];
  const columns = isMobile ? 3 : 5;
  const tileWidth = 2.4 / columns;
  ctx.strokeStyle = lit ? '#ab8f89' : '#302936';
  ctx.lineWidth = lit ? .85 : .65;
  for (let row = last; row >= first; row--) {
    for (let column = 0; column < columns; column++) {
      const left = -1.2 + column * tileWidth;
      floorQuad(ctx, project, left, left + tileWidth, row, row + 1);
      ctx.fillStyle = colors[((row * 3 + column * 7) % 4 + 4) % 4];
      ctx.fill();
      if (!isMobile) ctx.stroke();
    }
  }
}

function drawFloorLights(ctx: CanvasRenderingContext2D, project: FloorProjection, time: number, camera: number, height: number, occluders: SceneOccluder[]): void {
  if (time >= sceneRelightEnd) return;
  const spacing = 2.48;
  const revealInterval = lightInterval * spacing / 1.6;
  const edge = 1.9;
  const halfWidth = .41;
  const firstVisible = Math.max(0, Math.floor((camera - edge) / spacing));
  const lastLit = Math.floor(time / revealInterval);
  const fade = Math.min(1, (sceneRelightEnd - time) / .65);
  ctx.save();
  for (const shape of occluders) {
    ctx.beginPath();
    ctx.rect(0, 0, ctx.canvas.width, height);
    if ('points' in shape) {
      ctx.moveTo(shape.points[0].x, shape.points[0].y);
      for (const point of shape.points.slice(1)) ctx.lineTo(point.x, point.y);
      ctx.closePath();
    } else {
      ctx.rect(shape.left, shape.top, shape.width, shape.height);
    }
    ctx.clip('evenodd');
  }
  for (let index = lastLit; index >= firstVisible; index--) {
    const intensity = fade * Math.min(1, (time - index * revealInterval) / .19);
    const near = index * spacing + sceneRandom(index, 9) * .17;
    const far = near + edge;
    if (far <= camera - .4 || project(0, far).y >= height) continue;
    const lateral = (sceneRandom(index, 17) * 2 - 1) * .71;
    ctx.save();
    ctx.globalAlpha = intensity;
    floorQuad(ctx, project, lateral - halfWidth, lateral + halfWidth, Math.max(camera - .5, near), far);
    ctx.clip();
    drawPaving(ctx, project, Math.max(Math.floor(camera) - 1, Math.floor(near)), Math.floor(far), true);
    ctx.restore();
  }
  ctx.restore();
}

function drawTelevisionFault(ctx: CanvasRenderingContext2D, time: number, windows: LightWindow[]): void {
  const elapsed = time - sideLightStart;
  const cycle = Math.floor(elapsed / 2.6);
  const age = elapsed % 2.6;
  if (age < .2 || age > 2.44) return;
  if (cycle !== faultCycle) {
    faultCycle = cycle;
    faultTarget = undefined;
  }
  if (!faultTarget) {
    const ahead = windows.filter(light => {
      const x = light.points.reduce((sum, point) => sum + point.x, 0) / 4;
      const y = light.points.reduce((sum, point) => sum + point.y, 0) / 4;
      return light.depth > faultDepth && light.opacity > .35 && x > 0 && x < ctx.canvas.width && y > 0 && y < ctx.canvas.height;
    });
    const selected = ahead[Math.floor(sceneRandom(cycle, 82) * ahead.length)];
    if (!selected) return;
    faultTarget = selected.id;
    faultDepth = selected.depth;
  }
  const light = windows.find(window => window.id === faultTarget);
  if (!light) return;
  const left = Math.min(...light.points.map(point => point.x));
  const top = Math.min(...light.points.map(point => point.y));
  const width = Math.max(...light.points.map(point => point.x)) - left;
  const height = Math.max(...light.points.map(point => point.y)) - top;
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(light.points[0].x, light.points[0].y);
  for (const point of light.points.slice(1)) ctx.lineTo(point.x, point.y);
  ctx.closePath();
  ctx.clip();
  ctx.globalAlpha = light.opacity * Math.min(1, (age - .2) / .15, (2.44 - age) / .36);
  const bars = ['#ded8ba', '#d8bd48', '#62c6c6', '#5aa06d', '#aa538d', '#b54f52', '#505a9e'];
  for (let band = 0; band < 16; band++) {
    const shift = (sceneRandom(band + Math.floor(time * 9), 12) - .5) * width * .2;
    for (let bar = -1; bar <= bars.length; bar++) {
      ctx.fillStyle = bars[(bar + bars.length) % bars.length];
      ctx.fillRect(left + bar * width / bars.length + shift, top + band * height / 16, width / bars.length + 1, height / 16 + 1);
    }
  }
  ctx.fillStyle = '#241f354d';
  for (let y = top; y < top + height; y += 4) ctx.fillRect(left, y, width, 1);
  ctx.restore();
}

function render(time: number): void {
  const surface = canvas.value;
  const ctx = surface?.getContext('2d');
  if (!surface || !ctx) return;
  const w = surface.width;
  const h = surface.height;
  const span = Math.min(w * .56, h * 1.02);
  const center = w * .5;
  const horizon = h * .5;
  const camera = cameraDepth(time);
  const project = floorProjection(camera, center, horizon, span, h);
  const sideLightTime = time - sideLightStart;
  const dark = sideLightTime < 0 || (time >= sideLightEnd && time < sceneRelightStart);
  const floorLit = time < sceneRelightEnd;
  const lightWindows: LightWindow[] = [];
  const occluders: SceneOccluder[] = [];

  if (!dark && !backgroundGlow) {
    const glow: CanvasGradient = ctx.createRadialGradient(center, horizon, 0, center, horizon, Math.max(w, h) * .64);
    glow.addColorStop(0, '#b5a4c9');
    glow.addColorStop(.27, '#6a587d');
    glow.addColorStop(.67, '#242035');
    glow.addColorStop(1, '#12131d');
    backgroundGlow = glow;
  }
  ctx.fillStyle = dark ? '#000' : backgroundGlow ?? '#12131d';
  ctx.fillRect(0, 0, w, h);

  const nearestBay = Math.ceil(camera / baySpacing) - 1;
  const farthestBay = nearestBay + bays.length - 1;
  if (!dark) drawPaving(ctx, project, Math.floor(camera) - 1, Math.ceil((farthestBay + 1) * baySpacing), false);

  function line(x1: number, y1: number, x2: number, y2: number, width: number, color: string): void {
    ctx!.beginPath();
    ctx!.moveTo(x1, y1);
    ctx!.lineTo(x2, y2);
    ctx!.lineWidth = width;
    ctx!.strokeStyle = color;
    ctx!.stroke();
  }

  const sides = [-1, 1];
  const firstLitBay = Math.ceil(cameraDepth(sideLightStart) / baySpacing);
  const corridorScale = (depth: number) => perspectiveScale(camera, depth);
  const bayScale = (bay: number) => corridorScale(bay * baySpacing);
  const corridorPoint = (x: number, y: number, depth: number) => {
    const scale = corridorScale(depth);
    return { x: center + x * scale, y: horizon + (y - h * cameraLift) * scale };
  };
  function drawBench(bay: number, side: number): void {
    const inner = span * .68 * side;
    const outer = span * .96 * side;
    const ground = h * groundLevel;
    const seat = ground - h * .085;
    const back = seat - h * .085;
    const near = bay * baySpacing + .85 + sceneRandom(bay, 111) * .8;
    const far = near + 1.72;
    type Point = [x: number, y: number, depth: number];
    const face = (color: string, vertices: Point[]) => {
      const points = vertices.map(vertex => corridorPoint(...vertex));
      if (floorLit) occluders.push({ points });
      if (dark) return;
      ctx!.fillStyle = color;
      ctx!.beginPath();
      ctx!.moveTo(points[0].x, points[0].y);
      for (const point of points.slice(1)) ctx!.lineTo(point.x, point.y);
      ctx!.closePath();
      ctx!.fill();
    };
    for (const depth of [far - .12, near + .12]) {
      face('#625a63', [[inner, seat, depth], [outer, seat, depth], [outer, ground, depth], [inner, ground, depth]]);
    }
    face('#7c717c', [[outer, back, near], [outer, back, far], [outer, seat, far], [outer, seat, near]]);
    face('#bbafb6', [[inner, seat, near], [outer, seat, near], [outer, seat, far], [inner, seat, far]]);
    face('#8b7e89', [[inner, seat, near], [inner, seat, far], [inner, seat + h * .025, far], [inner, seat + h * .025, near]]);
    if (dark) return;
    const edge = corridorPoint(outer, back, near);
    const farEdge = corridorPoint(outer, back, far);
    line(edge.x, edge.y, farEdge.x, farEdge.y, Math.max(.7, h * .004 * corridorScale(near)), '#a99ba5');
  }
  const stoneWidth = (scale: number) => h * .135 * scale;
  const roofJoint = (scale: number, side: number) => {
    const width = stoneWidth(scale);
    const x = center + side * span * scale;
    const y = horizon - h * (.57 + cameraLift) * scale;
    return {
      outer: x + side * width * .5,
      inner: x - side * width * .5,
      top: y - width * .64,
      corner: y - width * .16,
      bottom: y,
    };
  };

  for (let bay = farthestBay; bay >= nearestBay; bay--) {
    const bayIndex = (bay + bays.length) % bays.length;
    const clusters = bays[bayIndex];
    const scale = bayScale(bay);
    const half = span * scale;
    const top = horizon - h * (.57 + cameraLift) * scale;
    const bottom = horizon + h * (groundLevel - cameraLift) * scale;
    const beam = Math.max(1, h * scale * .025);
    const width = Math.max(1, stoneWidth(scale));
    const pillarWidth = width * 1.5;
    const beamDepth = width * .64;
    const beamLeft = center - half - pillarWidth * .68;
    const beamRight = center + half + pillarWidth * .68;
    if (!dark) {
      for (const side of sides) {
        const far = roofJoint(bayScale(bay + 1), side);
        const near = roofJoint(scale, side);
        ctx.fillStyle = '#e8e6df';
        ctx.beginPath();
        ctx.moveTo(far.outer, far.top);
        ctx.lineTo(near.outer, near.top);
        ctx.lineTo(near.outer, near.corner);
        ctx.lineTo(far.outer, far.corner);
        ctx.closePath();
        ctx.fill();
        ctx.fillStyle = '#b6b1b4';
        ctx.beginPath();
        ctx.moveTo(far.outer, far.corner);
        ctx.lineTo(near.outer, near.corner);
        ctx.lineTo(near.inner, near.bottom);
        ctx.lineTo(far.inner, far.bottom);
        ctx.closePath();
        ctx.fill();
        line(far.outer, far.corner, near.outer, near.corner, Math.max(.5, beam * .055), '#f6f2ea');
      }
      ctx.fillStyle = '#efede5';
      ctx.fillRect(beamLeft, top - beamDepth, beamRight - beamLeft, beamDepth * .74);
      ctx.fillStyle = '#b1aaae';
      ctx.beginPath();
      ctx.moveTo(beamLeft, top - beamDepth * .26);
      ctx.lineTo(beamRight, top - beamDepth * .26);
      ctx.lineTo(beamRight, top + beam * .1);
      ctx.lineTo(beamLeft, top + beam * .1);
      ctx.closePath();
      ctx.fill();
      line(beamLeft, top - beamDepth * .26, beamRight, top - beamDepth * .26, Math.max(.7, beam * .055), '#fffaf1');
    }
    if (sceneRandom(bay, 103) < .36) drawBench(bay, sceneRandom(bay, 107) < .5 ? -1 : 1);
    for (const side of sides) {
      const x = center + side * half;
      const brickBlock = (y: number, blockWidth: number, height: number) => {
        const left = x - blockWidth / 2;
        const right = x + blockWidth / 2;
        const corner = x - side * blockWidth * .16;
        if (floorLit && y + height > horizon && y < h && left < w && right > 0) {
          occluders.push({ left, top: y, width: blockWidth, height });
        }
        if (dark || left > w + beam || right < -beam) return;
        ctx.fillStyle = '#a45646';
        ctx.fillRect(left, y, blockWidth, height);
        ctx.fillStyle = '#753b37';
        ctx.fillRect(side < 0 ? corner : left, y, side < 0 ? right - corner : corner - left, height);
        line(corner, y, corner, y + height, Math.max(.7, beam * .055), '#d88f75');
      };
      brickBlock(top, pillarWidth, bottom - top);
      const left = x - pillarWidth / 2;
      const right = x + pillarWidth / 2;
      const corner = x - side * pillarWidth * .16;
      const courses = isMobile ? 12 : 17;
      const courseHeight = (bottom - top) / courses;
      const mortarWidth = Math.max(.4, beam * .045);
      for (let course = 0; course < courses; course++) {
        const y = top + course * courseHeight;
        if (dark || left > w + mortarWidth || right < -mortarWidth || y + courseHeight < 0 || y > h) continue;
        line(left, y, right, y, mortarWidth, '#ddae967b');
        const offset = course % 2 === 0 ? .32 : .69;
        const frontJoint = left + (corner - left) * offset;
        const sideJoint = corner + (right - corner) * (1 - offset);
        line(frontJoint, y, frontJoint, y + courseHeight, mortarWidth, '#ddae967b');
        line(sideJoint, y, sideJoint, y + courseHeight, mortarWidth, '#ddae967b');
      }
      brickBlock(top - beam * .12, pillarWidth * 1.32, beam * .38);
      brickBlock(top + beam * .26, pillarWidth * 1.2, beam * .4);
      if (!dark) line(x - pillarWidth * .52, top + beam * .66, x + pillarWidth * .52, top + beam * .66, mortarWidth, '#66342eaf');
      brickBlock(bottom - beam * .66, pillarWidth * 1.22, beam * .35);
      brickBlock(bottom - beam * .31, pillarWidth * 1.4, beam * .31);
    }
    if (dark) continue;
    if (canopyAtlas) {
      const scale = corridorScale((bay + .5) * baySpacing);
      const width = span * scale * (256 / 112);
      const height = h * scale * .24;
      const y = horizon - h * (.80 + cameraLift) * scale;
      if (y + height > 0 && y < h) ctx.drawImage(canopyAtlas, 0, bayIndex * 64, 256, 64, center - width / 2, y, width, height);
    } else for (const leaf of canopy[bayIndex]) {
      const depth = (bay + leaf.depth) * baySpacing;
      const leafScale = corridorScale(depth);
      const size = h * leaf.size * leafScale;
      const at = { x: center + leaf.x * span * leafScale, y: horizon + (-h * .68 - h * cameraLift) * leafScale };
      const margin = size + 1;
      if (at.x + margin < 0 || at.x - margin > w || at.y + margin < 0 || at.y - margin > h) continue;
      const angle = leaf.angle + Math.sin(time * .72 + leaf.angle) * .14;
      ctx.fillStyle = leaf.color;
      ctx.beginPath();
      appendCanopyLeaf(ctx, at.x, at.y, size, angle);
      ctx.fill();
    }

    for (const [index, cluster] of clusters.entries()) {
      const flowerDepth = (bay + .21 + (index % 3) * .24) * baySpacing;
      const flowerRoot = corridorPoint((cluster.position * 2 - 1) * span, -h * .57, flowerDepth);
      const x = flowerRoot.x;
      const flowerTop = flowerRoot.y;
      const length = cluster.length * h * corridorScale(flowerDepth);
      const margin = length + 1;
      if (x + margin < 0 || x - margin > w || flowerTop + length + margin < 0 || flowerTop - margin > h) continue;
      const sway = Math.sin(time * .77 + cluster.phase) * length * .105;
      if (flowerAtlas) {
        const size = length * spriteSize / spriteStem;
        ctx.setTransform(1, 0, sway / length, 1, x, flowerTop);
        ctx.drawImage(flowerAtlas, index * spriteSize, bayIndex * spriteSize, spriteSize, spriteSize,
          -size / 2, -20 * length / spriteStem, size, size);
        ctx.resetTransform();
      } else {
        paintFlower(ctx, cluster, x, flowerTop, length, sway, beam * .095);
      }
    }
    if (sideLightTime >= 0 && time < sideLightEnd && bay >= firstLitBay) {
      const bayAge = sideLightTime - (bay - firstLitBay) * .9;
      if (bayAge >= 0) {
        const lightOpacity = (zone: number, slot: number) => {
          const firstSlot = sceneRandom(bay, zone + 31) < .5 ? 0 : 1;
          const delay = zone * .27 + (slot === firstSlot ? 0 : .12);
          return Math.max(0, Math.min(1, (bayAge - delay) / .13, (sideLightEnd - time) / .58));
        };
        const gap = h * .09;
        const halfLight = h * .19;
        const near = bay * baySpacing - .18;
        const far = near + baySpacing - .48;
        const halfRoofLight = Math.min(halfLight, span * .32);
        sides.forEach((side, index) => {
          const roofX = side * (halfRoofLight + gap / 2);
          const roofY = -h * .55;
          const roofOpacity = lightOpacity(1, index);
          if (roofOpacity > 0) lightWindows.push({ id: `roof-${bay}-${side}`, depth: near, opacity: roofOpacity, points: [
            corridorPoint(roofX - halfRoofLight, roofY, near),
            corridorPoint(roofX + halfRoofLight, roofY, near),
            corridorPoint(roofX + halfRoofLight, roofY, far),
            corridorPoint(roofX - halfRoofLight, roofY, far),
          ] });
          const wallX = side * (span - h * .026);
          [-h * .29 - halfLight - gap / 2, -h * .29 + halfLight + gap / 2].forEach((row, rowIndex) => {
            const wallOpacity = lightOpacity(side < 0 ? 0 : 2, rowIndex);
            if (wallOpacity === 0) return;
            const top = row - halfLight;
            const bottom = row + halfLight;
            lightWindows.push({ id: `wall-${bay}-${side}-${rowIndex}`, depth: near, opacity: wallOpacity, points: [
              corridorPoint(wallX, top, near),
              corridorPoint(wallX, bottom, near),
              corridorPoint(wallX, bottom, far),
              corridorPoint(wallX, top, far),
            ] });
          });
        });
      }
    }
  }

  if (!dark) for (const petal of driftingPetals) {
    const x = (petal.x + Math.sin(petal.phase + time * .5) * .045) * w;
    const y = (petal.y + time * petal.speed) % 1 * h;
    ctx.fillStyle = '#eed4f4a6';
    ctx.beginPath();
    ctx.ellipse(x, y, Math.max(1, h * .004), Math.max(.6, h * .0016), petal.phase + time * .5, 0, Math.PI * 2);
    ctx.fill();
  }
  if (!dark && time < sceneRelightStart) {
    if (lightWindows.length) {
      unlitScene ??= document.createElement('canvas');
      if (unlitScene.width !== w || unlitScene.height !== h) {
        unlitScene.width = w;
        unlitScene.height = h;
      }
      unlitScene.getContext('2d')?.drawImage(surface, 0, 0);
    }
    ctx.fillStyle = '#000';
    ctx.fillRect(0, 0, w, h);
    for (const light of lightWindows) {
      const left = Math.max(0, Math.floor(Math.min(...light.points.map(point => point.x))));
      const top = Math.max(0, Math.floor(Math.min(...light.points.map(point => point.y))));
      const width = Math.min(w, Math.ceil(Math.max(...light.points.map(point => point.x)))) - left;
      const height = Math.min(h, Math.ceil(Math.max(...light.points.map(point => point.y)))) - top;
      if (width <= 0 || height <= 0) continue;
      ctx.save();
      ctx.beginPath();
      ctx.moveTo(light.points[0].x, light.points[0].y);
      for (const point of light.points.slice(1)) ctx.lineTo(point.x, point.y);
      ctx.closePath();
      ctx.clip();
      ctx.globalAlpha = light.opacity;
      if (unlitScene) ctx.drawImage(unlitScene, left, top, width, height, left, top, width, height);
      ctx.restore();
    }
    ctx.globalAlpha = 1;
  }
  if (time >= sceneRelightStart && time < sceneRelightEnd) {
    const progress = (time - sceneRelightStart) / sceneRelightDuration;
    const halfSize = Math.max(w / 2, horizon, h - horizon) / (1 + 19 * (1 - progress));
    ctx.fillStyle = '#000';
    ctx.beginPath();
    ctx.rect(0, 0, w, h);
    ctx.rect(center - halfSize, horizon - halfSize, halfSize * 2, halfSize * 2);
    ctx.fill('evenodd');
  }
  drawFloorLights(ctx, project, time, camera, h, occluders);
  if (time < sideLightEnd) drawTelevisionFault(ctx, time, lightWindows);
}

onMounted(() => {
  const surface = canvas.value;
  if (!surface) return;
  if (isMobile) {
    flowerAtlas = createFlowerAtlas();
    canopyAtlas = createCanopyAtlas();
  }
  const animate = (now: number) => {
    // No redraw while the window is in the background; the browser already throttles the
    // callback, this only removes the wasted full-screen paint.
    if (document.hidden) { frame = requestAnimationFrame(animate); return; }
    startedAt ??= now;
    // Accept slightly early callbacks without drawing on every high-refresh frame.
    // Weak phones keep the canopy at ~33fps instead of 60: it drifts slowly enough that
    // the difference is invisible, but it halves the full-screen redraw cost.
    if (now - lastDraw >= (isMobile ? (isLowPowerDevice() ? 30 : 14) : 16)) {
      const time = (now - startedAt) / 1000;
      render(time);
      lastDraw = now;
    }
    frame = requestAnimationFrame(animate);
  };
  observer = new ResizeObserver(() => {
    const cssWidth = surface.clientWidth;
    const cssHeight = surface.clientHeight;
    const ratio = themePixelRatio(cssWidth, cssHeight, isMobile);
    const width = Math.max(1, Math.round(cssWidth * ratio));
    const height = Math.max(1, Math.round(cssHeight * ratio));
    if (surface.width !== width || surface.height !== height) {
      surface.width = width;
      surface.height = height;
      backgroundGlow = undefined;
    }
    render(startedAt === undefined ? .64 : (lastDraw - startedAt) / 1000);
  });
  observer.observe(surface);
  if (!matchMedia('(prefers-reduced-motion: reduce)').matches) frame = requestAnimationFrame(animate);
});

onBeforeUnmount(() => {
  observer?.disconnect();
  cancelAnimationFrame(frame);
});
</script>

<template>
  <div class="theme-background-surface absolute inset-0 overflow-hidden bg-black">
    <LyricsFlightTheme class="wisteria-flight" follow-vertical :background-only="backgroundOnly" :lines="lines ?? []" :active="active ?? -1" :time="time"
      cover="" title="" artist="" :analyser="null" @seek="emit('seek', $event)" @camera-lift="cameraLift = $event">
      <canvas ref="canvas" class="theme-native-background pointer-events-none absolute inset-0 h-full w-full" aria-hidden="true" />
    </LyricsFlightTheme>
  </div>
</template>

<style scoped>
.wisteria-flight { background: transparent; }
</style>
