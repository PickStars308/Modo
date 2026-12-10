<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio } from '../lib/themeAnimation';

const props = defineProps<{
  customBackground?: boolean;
  backgroundOnly?: boolean;
  lines: { text: string; time: number }[];
  active: number;
  time?: number;
  trackDuration?: number;
  glowColor?: string;
  glowPerCharacter?: boolean;
  title?: string;
}>();
const canvas = ref<HTMLCanvasElement | null>(null);
const emit = defineEmits<{ seek: [time: number] }>();
const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
type Camera = { x: number; y: number; z: number; yaw: number };
type Point = { x: number; y: number; scale: number };
type Sword = { x: number; z: number; height: number; width: number; lean: number; leanZ: number; angle: number };
const field = computed(() => {
  let seed = 24731;
  for (const letter of props.title ?? '') seed = Math.imul(seed ^ letter.codePointAt(0)!, 16777619) >>> 0;
  function random(): number {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  }
  function swordAt(x: number, z: number, featured = false): Sword {
    return {
      x, z, height: 9.8 + random() * 3.5, width: 1.28 + random() * .46,
      lean: featured ? (random() - .5) * .065 : (random() < .5 ? -1 : 1) * (.24 + random() * .37),
      leanZ: featured ? 0 : (random() - .5) * .42,
      angle: (random() - .5) * (featured ? .8 : 1.9),
    };
  }
  let x = (random() - .5) * 3;
  let z = 14 + random() * 3;
  const featured = Array.from({ length: 14 }, () => {
    const sword = swordAt(x, z, true);
    x = Math.max(-19, Math.min(19, x * .45 + (random() - .5) * 30));
    z += 5.4 + random() * 4.5;
    return sword;
  });
  const all = [...featured];
  const end = Math.max(68, z + 25);
  let anchor = 0;
  for (let depth = 10; depth < end; depth += 6.6 + random() * 5.2) {
    while (anchor + 1 < featured.length && featured[anchor + 1].z < depth) anchor += 1;
    const near = Math.abs(featured[anchor].z - depth) < 9 ? featured[anchor].x : 0;
    const side = random() < .5 ? -1 : 1;
    const position = near + side * (10 + random() * 26);
    const distance = depth + random() * 5;
    if (all.every(sword => Math.hypot(sword.x - position, sword.z - distance) >= 8)) {
      all.push(swordAt(position, distance));
    }
  }
  return { featured, all: all.sort((a, b) => b.z - a.z) };
});
const water = Array.from({ length: 144 }, (_, i) => ({
  x: Math.sin(i * 81.7) * 45, z: 2 + i * 29.17 % 72, length: .4 + i % 9 * .19,
}));

const route = computed(() => {
  const swords = field.value.featured;
  let seed = 12917;
  for (const letter of props.title ?? '') seed = Math.imul(seed ^ letter.codePointAt(0)!, 16777619) >>> 0;
  const nextRandom = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0);
  let previous: Sword | undefined;
  let unused = [...swords];
  return props.lines.map(() => {
    if (!unused.length) unused = [...swords];
    const from = previous;
    const ranked = from ? unused.filter(sword => sword !== from).map(sword => ({
      sword, distance: Math.hypot(sword.x - from.x, sword.z - from.z),
    })).sort((a, b) => b.distance - a.distance) : [];
    const distant = ranked.filter(item => item.distance >= 9);
    const candidates = distant.length ? distant.map(item => item.sword)
      : ranked.length ? [ranked[0].sword] : unused;
    const sword = candidates[nextRandom() % candidates.length];
    unused.splice(unused.indexOf(sword), 1);
    const whip = Boolean(from) && (nextRandom() >>> 16) % 3 === 0;
    previous = sword;
    return { sword, whip };
  });
});

const shot = computed(() => {
  const line = props.lines[props.active];
  const time = props.time ?? line?.time ?? 0;
  if (props.backgroundOnly || !line || time < line.time) return null;
  const end = props.lines[props.active + 1]?.time ?? (props.trackDuration || line.time + 5);
  const duration = Math.max(.18, end - line.time);
  const age = time - line.time;
  const entry = route.value[props.active];
  return age < duration && entry ? { ...entry, text: line.text, age, progress: age / duration } : null;
});
function inscriptionRows(text: string): string[] {
  return text.match(/[\p{Script=Latin}\p{N}][\p{Script=Latin}\p{Mark}\p{N}]*(?:['’\-][\p{Script=Latin}\p{Mark}\p{N}]+)*[.,!?;:…]*|\S/gu) ?? [];
}

const inscriptions = computed(() => {
  const visible = new Map<Sword, string[]>();
  if (!shot.value) return visible;
  for (const offset of [-1, 1, 0]) {
    const index = props.active + offset;
    const line = props.lines[index];
    const sword = route.value[index]?.sword;
    if (sword && line?.text.trim()) visible.set(sword, inscriptionRows(line.text));
  }
  return visible;
});
const overview: Camera = { x: 0, y: 8.5, z: -3, yaw: 0 };
const camera = { ...overview };
let viewCos = 1, viewSin = 0;
const tilt = .09;
let width = 0, height = 0, focal = 0, waterTime = 0, previous = 0, frame = 0;
let observer: ResizeObserver | undefined;

function cameraTarget(): Camera {
  const cue = shot.value;
  if (!cue) return overview;
  const sword = cue.sword;
  const t = reduced.matches ? .5 : cue.progress;
  const descent = t * t * (3 - 2 * t);
  const glyphCount = inscriptions.value.get(sword)?.length ?? 0;
  const rows = Math.ceil(glyphCount / Math.max(1, Math.ceil(glyphCount / 15)));
  const travel = Math.min(sword.height * .50, Math.max(2.1, rows * .57));
  const y = sword.height * .71 - travel * descent;
  const side = props.active % 2 ? -1 : 1;
  if (!reduced.matches && props.active % 4 === 2) {
    const orbit = side * (-.32 + 2.9 * descent);
    return { x: sword.x + y * sword.lean + Math.sin(orbit) * 7.6, y,
      z: sword.z - Math.cos(orbit) * 7.6, yaw: -orbit };
  }
  const arc = reduced.matches ? 0 : side * (1.7 * Math.cos(t * Math.PI) + .55 * Math.sin(t * Math.PI));
  const gap = 7.7 - Math.sin(t * Math.PI) * .9;
  return { x: sword.x + y * sword.lean + arc, y, z: sword.z - gap, yaw: Math.atan2(-arc, gap) };
}

function project(x: number, y: number, z: number): Point | undefined {
  const dx = x - camera.x;
  const dz = z - camera.z;
  const distance = dx * viewSin + dz * viewCos;
  const horizontal = dx * viewCos - dz * viewSin;
  const vertical = y - camera.y;
  const depth = distance - vertical * tilt;
  if (distance < 2.8 || depth < 2.8) return;
  const scale = focal / depth;
  return { x: width / 2 + horizontal * scale, y: height / 2 - (vertical + distance * tilt) * scale, scale };
}

function projectMoon(horizontal: number, vertical: number): Point | undefined {
  return project(52 + horizontal * .957, vertical, 220 + horizontal * .29);
}

function paintMoon(ink: CanvasRenderingContext2D): void {
  const worldRadius = 54;
  const center = projectMoon(0, worldRadius / 3);
  if (!center) return;
  const { x, y } = center;
  const radius = worldRadius * center.scale;
  const outline = Array.from({ length: 64 }, (_, index) => {
    const angle = index / 64 * Math.PI * 2;
    return projectMoon(Math.cos(angle) * worldRadius, worldRadius / 3 + Math.sin(angle) * worldRadius);
  });
  if (!outline.every(point => point !== undefined)) return;
  const halfChord = worldRadius * Math.sqrt(8 / 9);
  const left = projectMoon(-halfChord, 0);
  const right = projectMoon(halfChord, 0);
  if (!left || !right || Math.abs(right.x - left.x) < 1) return;
  const horizon = (left.y + right.y) / 2;
  const waterSlope = (right.y - left.y) / (right.x - left.x);
  const waterAt = (screenX: number) => left.y + (screenX - left.x) * waterSlope;
  const halo = ink.createRadialGradient(x, y, radius * .84, x, y, radius * 1.75);
  halo.addColorStop(0, '#87b9d31f');
  halo.addColorStop(.18, '#80b8d348');
  halo.addColorStop(.46, '#5087a51f');
  halo.addColorStop(1, '#41708c00');
  ink.fillStyle = halo;
  ink.fillRect(x - radius * 1.75, y - radius * 1.75, radius * 3.5, radius * 3.5);
  ink.beginPath();
  outline.forEach((point, index) => index ? ink.lineTo(point.x, point.y) : ink.moveTo(point.x, point.y));
  ink.closePath();
  ink.fillStyle = '#010207';
  ink.fill();
  ink.strokeStyle = '#6e9db7a0';
  ink.lineWidth = 1.2;
  ink.stroke();
  ink.save();
  ink.clip();
  ink.fillStyle = '#14233185';
  ink.beginPath();
  ink.moveTo(0, waterAt(0));
  ink.lineTo(width, waterAt(width));
  ink.lineTo(width, height);
  ink.lineTo(0, height);
  ink.fill();
  ink.strokeStyle = '#6984915c';
  ink.beginPath();
  ink.moveTo(left.x, left.y);
  ink.lineTo(right.x, right.y);
  ink.stroke();
  ink.restore();
  ink.save();
  ink.lineCap = 'round';
  for (let band = 0; band < 24; band += 1) {
    const depth = (band + .75) / 24;
    const rippleY = horizon + depth ** 1.6 * radius * .96;
    const wave = Math.sin(waterTime * (1.8 + depth) + band * 1.37);
    const reach = radius * (.88 + depth * .34);
    const shift = wave * radius * (.025 + depth * .09);
    ink.lineWidth = .6 + depth * 1.7;
    ink.strokeStyle = band % 3 === 0 ? '#79aabe' : '#364e61';
    ink.globalAlpha = (1 - depth) * (.12 + (wave + 1) * .1);
    ink.beginPath();
    const start = x - reach + shift;
    const end = x + reach * .92 + shift;
    ink.moveTo(start, rippleY + waterAt(start) - horizon);
    ink.lineTo(end, rippleY + waterAt(end) - horizon);
    ink.stroke();
  }
  ink.restore();
}

function paintLake(ink: CanvasRenderingContext2D): void {
  const horizon = height / 2 - tilt * focal;
  const sky = ink.createLinearGradient(0, 0, 0, horizon);
  sky.addColorStop(0, '#02040a');
  sky.addColorStop(.72, '#0a101b');
  sky.addColorStop(1, '#1c2c39');
  ink.fillStyle = sky;
  ink.fillRect(0, 0, width, horizon + 1);
  const lake = ink.createLinearGradient(0, horizon, 0, height);
  lake.addColorStop(0, '#172631');
  lake.addColorStop(.34, '#0c1521');
  lake.addColorStop(1, '#020407');
  ink.fillStyle = lake;
  ink.fillRect(0, horizon, width, height - horizon);
  ink.fillStyle = '#090e18';
  ink.beginPath();
  ink.moveTo(0, horizon);
  for (let i = 0; i <= 72; i += 1) {
    const ridge = Math.abs(Math.sin(i * .18) * Math.cos(i * .076 + camera.x * .018));
    ink.lineTo(i * width / 72, horizon - ridge * height * .098);
  }
  ink.lineTo(width, horizon);
  ink.fill();
  const mist = ink.createLinearGradient(0, horizon - 16, 0, horizon + 55);
  mist.addColorStop(0, '#a1dbe300');
  mist.addColorStop(.3, '#8fb3c128');
  mist.addColorStop(1, '#a1dbe300');
  ink.fillStyle = mist;
  ink.fillRect(0, horizon - 16, width, 71);
  paintMoon(ink);
  ink.strokeStyle = '#9ad6d9';
  ink.lineWidth = 1;
  for (const mark of water) {
    const zone = Math.floor((camera.z + 2.8 - mark.z) / 72) + 1;
    const p = project(mark.x, 0, mark.z + zone * 72);
    if (!p || p.x < -80 || p.x > width || p.y > height) continue;
    ink.globalAlpha = .042 + .033 * Math.sin(waterTime * 1.8 + mark.z);
    ink.beginPath();
    ink.moveTo(p.x, p.y);
    ink.lineTo(p.x + p.scale * mark.length, p.y);
    ink.stroke();
  }
  ink.globalAlpha = 1;
}

function paintReflection(ink: CanvasRenderingContext2D, sword: Sword, foot: Point, selected: boolean): void {
  const tip = projectSword(sword, 0, .99, 0, true);
  const length = Math.max(1, (tip?.y ?? foot.y + foot.scale * 4) - foot.y);
  const reflection = ink.createLinearGradient(0, foot.y, 0, foot.y + length);
  reflection.addColorStop(0, selected ? '#9bebe658' : '#6b9bb927');
  reflection.addColorStop(.55, selected ? '#9bebe630' : '#6b9bb914');
  reflection.addColorStop(1, '#abedff00');
  ink.save();
  ink.beginPath();
  for (const contour of [bladeOutline, guardOutline, gripOutline, pommelOutline]) {
    const points = contour.map(([x, y]) => projectSword(sword, x, y, 0, true));
    if (!points.every(point => point !== undefined)) continue;
    points.forEach((point, index) => {
      const drift = Math.sin(point.y * .06 + waterTime * 2.8) * 2.5;
      if (index) ink.lineTo(point.x + drift, point.y);
      else ink.moveTo(point.x + drift, point.y);
    });
    ink.closePath();
  }
  ink.clip();
  ink.fillStyle = reflection;
  for (let row = 0; row < 32; row += 1) {
    const y = foot.y + (row + .18 * Math.sin(row * .8 + waterTime * 3)) * length / 32;
    ink.fillRect(0, y, width, Math.max(1, length * .019));
  }
  ink.restore();
  ink.strokeStyle = selected ? '#b5fff6' : '#729cae';
  for (let ring = 0; ring < 3; ring += 1) {
    const age = (waterTime * .44 + ring / 3) % 1;
    ink.globalAlpha = (1 - age) * (selected ? .48 : .22);
    ink.beginPath();
    const radius = .42 + age * 1.65;
    let started = false;
    for (let index = 0; index <= 24; index += 1) {
      const angle = index / 24 * Math.PI * 2;
      const point = project(sword.x + Math.cos(angle) * radius, 0, sword.z + Math.sin(angle) * radius);
      if (!point) {
        started = false;
      } else if (started) ink.lineTo(point.x, point.y);
      else {
        ink.moveTo(point.x, point.y);
        started = true;
      }
    }
    ink.stroke();
  }
  ink.globalAlpha = 1;
}

function projectSword(sword: Sword, x: number, height: number, thickness = 0, mirrored = false): Point | undefined {
  const y = height * sword.height;
  const span = x * sword.width;
  return project(sword.x + y * sword.lean + span * Math.cos(sword.angle) - thickness * Math.sin(sword.angle),
    mirrored ? -y : y, sword.z + y * sword.leanZ + span * Math.sin(sword.angle) + thickness * Math.cos(sword.angle));
}

function polygon(ink: CanvasRenderingContext2D, sword: Sword, contour: [number, number, number?][], fill: string | CanvasGradient, face = 0): void {
  const vertices = contour.map(([x, y, z]) => projectSword(sword, x, y, z ?? face));
  if (!vertices.every(point => point !== undefined)) return;
  ink.beginPath();
  vertices.forEach((point, i) => i ? ink.lineTo(point.x, point.y) : ink.moveTo(point.x, point.y));
  ink.closePath();
  ink.fillStyle = fill;
  ink.fill();
  ink.stroke();
}

const bladeOutline: [number, number][] = [[-.47, .77], [.47, .77], [.39, .36], [.30, .09], [.23, 0], [-.23, 0], [-.30, .09], [-.39, .36]];
const guardOutline: [number, number][] = [[-.97, .772], [-.84, .793], [-.36, .791], [.36, .791], [.84, .793], [.97, .772], [.81, .768], [.28, .772], [-.28, .772], [-.81, .768]];
const gripOutline: [number, number][] = [[-.14, .798], [.14, .798], [.12, .936], [-.12, .936]];
const pommelOutline: [number, number][] = [[-.12, .935], [-.20, .950], [-.15, .975], [0, .986], [.15, .975], [.20, .950], [.12, .935]];

function paintSword(ink: CanvasRenderingContext2D, sword: Sword, selected: boolean, refraction: number, opacity: number): void {
  const guard = projectSword(sword, 0, .78);
  if (!guard || guard.x < -180 || guard.x > width + 180) return;
  const blade = ink.createLinearGradient(guard.x - guard.scale * sword.width / 2, 0, guard.x + guard.scale * sword.width / 2, 0);
  blade.addColorStop(0, selected ? '#546f83' : '#344959');
  blade.addColorStop(.17, '#243141');
  blade.addColorStop(.51, '#0d1823');
  blade.addColorStop(.83, '#324354');
  blade.addColorStop(1, selected ? '#86aabb' : '#546d7c');
  const proximity = Math.min(1, guard.scale / 82);
  const flare = refraction * (selected ? 1 : .33);
  for (const side of [-1, 1]) {
    ink.save();
    ink.translate(side * (.65 + proximity * 1.4 + flare * 4), 0);
    ink.globalAlpha = opacity * (.15 + proximity * .09 + flare * .47);
    ink.strokeStyle = side < 0 ? '#43deff' : '#bb65e8';
    ink.shadowColor = ink.strokeStyle;
    ink.shadowBlur = 2.5 + proximity * 3 + flare * 8;
    ink.lineWidth = .75 + proximity * .55 + flare * 1.2;
    polygon(ink, sword, bladeOutline, 'transparent');
    ink.restore();
  }
  const facing = ((camera.z - sword.z) * Math.cos(sword.angle) - (camera.x - sword.x) * Math.sin(sword.angle))
    / Math.max(1, Math.hypot(camera.x - sword.x, camera.z - sword.z));
  const back = facing > 0;
  const face = back ? .095 : -.095;
  ink.globalAlpha = opacity;
  for (let i = 0; i < bladeOutline.length; i += 1) {
    const [x, y] = bladeOutline[i];
    const [nextX, nextY] = bladeOutline[(i + 1) % bladeOutline.length];
    ink.strokeStyle = '#405268';
    polygon(ink, sword, [[x, y, face], [nextX, nextY, face], [nextX, nextY, -face], [x, y, -face]], '#607586');
  }
  ink.strokeStyle = selected ? '#8bc9ca' : '#64829670';
  ink.lineWidth = selected ? .8 : .55;
  polygon(ink, sword, bladeOutline, blade, face);
  ink.strokeStyle = '#63768850';
  polygon(ink, sword, [[-.15, .74], [.14, .74], [.09, .21], [0, .14], [-.08, .21]], '#1019239c');
  polygon(ink, sword, [[.35, .76], [.47, .77], [.39, .36], [.30, .09], [.23, 0], [.16, 0], [.29, .38]], '#96a8b02e');
  const fittings = ink.createLinearGradient(0, guard.y - guard.scale * .22, 0, guard.y + guard.scale * .18);
  fittings.addColorStop(0, '#8c8b81');
  fittings.addColorStop(.35, '#484b4b');
  fittings.addColorStop(1, '#171b20');
  polygon(ink, sword, guardOutline, fittings);
  polygon(ink, sword, gripOutline, '#201b1b');
  for (let band = 0; band < 8; band += 1) {
    const y = .803 + band * .016;
    polygon(ink, sword, [[-.13, y], [.13, y + .006], [.13, y + .011], [-.13, y + .005]], '#56443a');
  }
  polygon(ink, sword, pommelOutline, '#575d61');
  ink.globalAlpha = 1;
  const letters = inscriptions.value.get(sword);
  if (!letters?.length || Math.abs(facing) < .045 || (!selected && Math.hypot(sword.x - camera.x, sword.z - camera.z) > 23)) return;
  const columns = Math.ceil(letters.length / 15);
  const rows = Math.ceil(letters.length / columns);
  const stepY = Math.min(.57, sword.height * .59 / rows);
  const stepX = .64 / columns;
  ink.save();
  ink.fillStyle = selected ? '#e5fff8' : '#91bfb8';
  ink.globalAlpha = (selected ? 1 : .27 * opacity) * Math.min(1, Math.abs(facing) * 4);
  const glow = props.glowColor;
  const litThrough = props.glowPerCharacter && selected ? (shot.value?.progress ?? 0) * letters.length : letters.length;
  const pixelRatio = (canvas.value?.width ?? width) / width;
  ink.textAlign = 'center';
  ink.textBaseline = 'middle';
  for (let i = 0; i < letters.length; i += 1) {
    const column = Math.floor(i / rows);
    const y = .685 - (i % rows + .5) * stepY / sword.height;
    const direction = back ? -1 : 1;
    const x = ((columns - 1) / 2 - column) * stepX * direction;
    const point = projectSword(sword, x, y, face);
    if (!point || point.x < -30 || point.x > width + 30 || point.y < -30 || point.y > height + 30) continue;
    const fontSize = Math.max(6, Math.min(38, point.scale * Math.min(sword.width * stepX * .83, stepY * .91)));
    const maxWidth = point.scale * sword.width * stepX * .95;
    ink.font = `600 ${fontSize}px "Microsoft YaHei", sans-serif`;
    const right = projectSword(sword, x + direction * .025, y, face);
    const below = projectSword(sword, x, y - .025, face);
    if (!right || !below) continue;
    const dx = .025 * sword.width * point.scale;
    const dy = .025 * sword.height * point.scale;
    ink.save();
    ink.transform((right.x - point.x) / dx, (right.y - point.y) / dx,
      (below.x - point.x) / dy, (below.y - point.y) / dy, point.x, point.y);
    if (glow && i < litThrough) {
      ink.save();
      ink.strokeStyle = glow;
      ink.shadowColor = glow;
      ink.lineJoin = 'round';
      ink.lineWidth = Math.max(1, fontSize * .12);
      ink.shadowBlur = Math.max(6, fontSize * .75) * pixelRatio;
      ink.strokeText(letters[i], 0, 0, maxWidth);
      ink.shadowBlur *= .46;
      ink.strokeText(letters[i], 0, 0, maxWidth);
      ink.restore();
    }
    ink.fillText(letters[i], 0, 0, maxWidth);
    ink.restore();
  }
  ink.restore();
}

function swordBounds(sword: Sword, left: number, right: number, bottom: number, top: number) {
  const points = [[left, bottom], [right, bottom], [left, top], [right, top]]
    .map(([x, y]) => projectSword(sword, x, y))
    .filter((point): point is Point => point !== undefined);
  if (!points.length) return;
  return {
    left: Math.min(...points.map(point => point.x)), right: Math.max(...points.map(point => point.x)),
    top: Math.min(...points.map(point => point.y)), bottom: Math.max(...points.map(point => point.y)),
  };
}

function seekInscription(event: MouseEvent): void {
  if (!shot.value || !canvas.value) return;
  const rect = canvas.value.getBoundingClientRect();
  const x = event.clientX - rect.left;
  const y = event.clientY - rect.top;
  for (const index of [props.active, props.active - 1, props.active + 1]) {
    const line = props.lines[index];
    const sword = route.value[index]?.sword;
    const length = sword ? inscriptions.value.get(sword)?.length ?? 0 : 0;
    if (!line || !sword || !length) continue;
    const rows = Math.ceil(length / Math.ceil(length / 15));
    const bottom = .685 - rows * Math.min(.57 / sword.height, .59 / rows);
    const bounds = swordBounds(sword, -.34, .34, bottom, .69);
    if (bounds && x >= bounds.left && x <= bounds.right && y >= bounds.top && y <= bounds.bottom) {
      emit('seek', line.time);
      return;
    }
  }
}

function foregroundOpacity(sword: Sword, lyric: ReturnType<typeof swordBounds>): number {
  if (!lyric) return 1;
  const hull = swordBounds(sword, -.52, .52, 0, .99);
  const guard = swordBounds(sword, -1, 1, .755, .81);
  const overlap = Math.max(0, ...[hull, guard].map(bounds => bounds ? Math.min(
    Math.min(bounds.right, lyric.right + 12) - Math.max(bounds.left, lyric.left - 12),
    Math.min(bounds.bottom, lyric.bottom + 12) - Math.max(bounds.top, lyric.top - 12),
  ) : 0));
  return 1 - .93 * Math.min(1, overlap / 11);
}

function schedule(): void {
  if (!frame && canvas.value) frame = requestAnimationFrame(draw);
}

function draw(now: number): void {
  frame = 0;
  const ink = canvas.value?.getContext('2d');
  if (!ink || !width || !height) return;
  const animate = !reduced.matches && !props.backgroundOnly && !document.hidden;
  const dt = previous && animate ? Math.min(.05, (now - previous) / 1000) : 1 / 60;
  previous = animate ? now : 0;
  if (animate) waterTime += dt;
  const target = cameraTarget();
  const cue = shot.value;
  const whip = animate && cue?.whip && cue.age < .34 ? Math.sin(Math.PI * cue.age / .34) : 0;
  const follow = animate ? 1 - Math.exp(-dt * (7 + whip * 17)) : 1;
  camera.x += (target.x - camera.x) * follow;
  camera.y += (target.y - camera.y) * follow;
  camera.z += (target.z - camera.z) * follow;
  const turn = target.yaw - camera.yaw;
  camera.yaw += Math.atan2(Math.sin(turn), Math.cos(turn)) * follow;
  viewCos = Math.cos(camera.yaw);
  viewSin = Math.sin(camera.yaw);
  if (props.customBackground) ink.clearRect(0, 0, width, height);
  else paintLake(ink);
  const selected = shot.value?.sword;
  const depth = (sword: Sword) => (sword.x - camera.x) * viewSin + (sword.z - camera.z) * viewCos;
  const visible = field.value.all.filter(sword => depth(sword) > 2.8 && depth(sword) < 90)
    .sort((a, b) => depth(b) - depth(a));
  if (!props.customBackground) {
    for (const sword of visible) {
      const foot = project(sword.x, 0, sword.z);
      if (foot && foot.x > -80 && foot.x < width + 80 && foot.y < height + 60) {
        paintReflection(ink, sword, foot, sword === selected);
      }
    }
  }
  const length = selected ? inscriptions.value.get(selected)?.length ?? 0 : 0;
  const rows = Math.ceil(length / Math.max(1, Math.ceil(length / 15)));
  const bottom = selected ? .685 - rows * Math.min(.57 / selected.height, .59 / Math.max(1, rows)) : 0;
  const lyric = selected && length ? swordBounds(selected, -.34, .34, bottom, .69) : undefined;
  const lyricDepth = selected ? depth(selected) : 0;
  for (const sword of visible) {
    const opacity = sword !== selected && depth(sword) < lyricDepth ? foregroundOpacity(sword, lyric) : 1;
    paintSword(ink, sword, sword === selected, whip, opacity);
  }
  if (animate) schedule();
}

function resize(): void {
  const element = canvas.value;
  if (!element) return;
  width = element.clientWidth;
  height = element.clientHeight;
  focal = Math.min(height * 1.1, width * 1.73);
  const dpr = themePixelRatio(width, height, isMobile);
  element.width = Math.round(width * dpr);
  element.height = Math.round(height * dpr);
  element.getContext('2d')?.setTransform(dpr, 0, 0, dpr, 0, 0);
  schedule();
}

watch([shot, () => props.glowColor, () => props.glowPerCharacter, () => props.customBackground], schedule);
onMounted(() => {
  if (!canvas.value) return;
  observer = new ResizeObserver(resize);
  observer.observe(canvas.value);
  document.addEventListener('visibilitychange', schedule);
  reduced.addEventListener('change', schedule);
  resize();
});
onBeforeUnmount(() => {
  observer?.disconnect();
  document.removeEventListener('visibilitychange', schedule);
  reduced.removeEventListener('change', schedule);
  cancelAnimationFrame(frame);
});
</script>

<template>
  <div class="sword-lake theme-background-surface">
    <canvas ref="canvas" aria-hidden="true" @click="seekInscription" />
    <p v-if="shot?.text" class="accessible-lyric">{{ shot.text }}</p>
  </div>
</template>

<style scoped>
.sword-lake { position: absolute; inset: 0; overflow: hidden; background: #020407; }
.sword-lake canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
.accessible-lyric { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
</style>
