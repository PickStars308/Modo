<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useThemeLoop } from '../lib/themeAnimation';
import { isMobile } from '../lib/platform';
import { themePixelRatio } from '../lib/themeAnimation';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  time?: number;
  glowColor?: string;
  glowPerCharacter?: boolean;
  backgroundMedia?: HTMLImageElement | HTMLVideoElement;
  cover: string;
  title: string;
  artist: string;
  analyser: AnalyserNode | null;
}>();
const emit = defineEmits<{ seek: [time: number] }>();
const canvas = ref<HTMLCanvasElement>();
const currentLine = computed(() => props.lines[props.active]);
const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const sceneHeight = 900;
const cityWidth = 3000;
const marketWidth = 3600;
let lastFrame = 0;
let elapsed = 0;
let staticRendered = false;
let context: CanvasRenderingContext2D | null = null;
let skyline: HTMLCanvasElement | undefined;
let market: HTMLCanvasElement | undefined;
let condensation: HTMLCanvasElement | undefined;
let windowScene: HTMLCanvasElement | undefined;
let lyricMask: HTMLCanvasElement | undefined;
let clearLetters: HTMLCanvasElement | undefined;
let maskKey = '';
const textMetrics = new Map<string, number>();
function measureWidth(ctx: CanvasRenderingContext2D, text: string): number {
  const key = ctx.font + ':' + text;
  const cached = textMetrics.get(key);
  if (cached !== undefined) return cached;
  const width = ctx.measureText(text).width;
  textMetrics.set(key, width);
  return width;
}
let writingLight: { x: number; y: number; radius: number; strength: number } | undefined;
// The line that just ended stays on the glass while water runs over it.
let retiredLetters: HTMLCanvasElement | undefined;
let retiredAt = 0;
let currentActive = -1;
let letterUnion: HTMLCanvasElement | undefined;
let letterCover: HTMLCanvasElement | undefined;
const coverDuration = .95;
const glassFonts = [
  'KaiTi, STKaiti, "Kaiti SC", cursive',
  'FangSong, STFangsong, "Songti SC", serif',
  'SimSun, "Songti SC", serif',
  '"Microsoft YaHei", "PingFang SC", sans-serif',
];

watch(() => [props.active, props.backgroundOnly, currentLine.value?.text], () => {
  // Freeze the writing that is on the glass right now, so water can cover it instead of
  // the glyphs blinking out when the next line starts.
  if (!props.backgroundOnly && lyricMask && lyricMask.width && props.active !== currentActive) {
    if (!retiredLetters) retiredLetters = document.createElement('canvas');
    if (retiredLetters.width !== lyricMask.width || retiredLetters.height !== lyricMask.height) {
      retiredLetters.width = lyricMask.width;
      retiredLetters.height = lyricMask.height;
    }
    const retired = retiredLetters.getContext('2d');
    if (retired) {
      retired.clearRect(0, 0, retiredLetters.width, retiredLetters.height);
      retired.drawImage(lyricMask, 0, 0);
      retiredAt = elapsed;
    }
  }
  currentActive = props.active;
  staticRendered = false;
  maskKey = '';
  textMetrics.clear();
});

watch(() => [props.time, props.glowColor, props.glowPerCharacter, props.backgroundMedia], () => { staticRendered = false; });

function waterCover(ctx: CanvasRenderingContext2D, w: number, h: number, progress: number, seed: number): void {
  const runs = 22;
  for (let run = 0; run < runs; run++) {
    const key = seed + run * 3.1;
    const x = (run + random(key) * .9) / runs * w;
    const width = w / runs * (.9 + random(key + 4.3) * 1.5);
    const start = random(key + 8.7) * h * .16;
    const travel = Math.min(1, Math.max(0, progress * (1.2 + random(key + 2.6) * .55) - start / h));
    if (travel <= 0) continue;
    const length = h * travel;
    const sheet = ctx.createLinearGradient(0, start, 0, start + length);
    sheet.addColorStop(0, '#ffffffff');
    sheet.addColorStop(.84, '#ffffffec');
    sheet.addColorStop(1, '#ffffff00');
    ctx.fillStyle = sheet;
    ctx.fillRect(x, start, width, length);
    // Each run keeps a bead of water at its head.
    ctx.beginPath();
    ctx.ellipse(x + width * .5, start + length, width * .42, width * .3, 0, 0, Math.PI * 2);
    ctx.fill();
  }
}

function layoutCanvas(canvas: HTMLCanvasElement | undefined, w: number, h: number): HTMLCanvasElement {
  const target = canvas ?? document.createElement('canvas');
  if (target.width !== w || target.height !== h) {
    target.width = w;
    target.height = h;
  } else {
    target.getContext('2d')?.clearRect(0, 0, w, h);
  }
  return target;
}

function wrapRows(characters: string[], perRow: number): string[][] {
  const size = Math.max(1, perRow);
  const rows: string[][] = [];
  for (let index = 0; index < characters.length; index += size) {
    rows.push(characters.slice(index, index + size));
  }
  return rows.length ? rows : [['♪']];
}

// The lettering removes condensation, revealing the moving street beneath it.
// Randomly partitioned rectangles guarantee disjoint text bounds.
function drawGlassLyrics(ctx: CanvasRenderingContext2D, viewWidth: number): void {
  if (props.backgroundOnly || !currentLine.value || !windowScene || !lyricMask || !clearLetters) return;
  const w = windowScene.width, h = windowScene.height;
  const age = Math.max(0, (props.time ?? currentLine.value.time) - currentLine.value.time) * 1000;
  const count = Array.from(currentLine.value.text.replace(/\s/gu, '')).length || 1;
  const next = props.lines[props.active + 1];
  const duration = Math.min(8, Math.max(.15, next ? next.time - currentLine.value.time : count * .28 + .4));
  const entrance = Math.min(.7, Math.max(.32, duration / count * 1.8), duration);
  const step = Math.max(.001, (duration - entrance * .7) / count);
  const writeDuration = ((count - 1) * step + entrance) * 1000;
  const key = [w, h, props.active, currentLine.value.text, Math.floor(Math.min(age, writeDuration + 3200) / 33)].join(':');
  const mask = lyricMask.getContext('2d')!;
  if (maskKey !== key) {
    maskKey = key;
    writingLight = undefined;
    if (lyricMask.width !== w || lyricMask.height !== h) {
      lyricMask.width = w;
      lyricMask.height = h;
    } else mask.clearRect(0, 0, w, h);
    const text = currentLine.value.text.trim() || '♪';
    const tokens = text.match(/[A-Za-z0-9]+(?:['’-][A-Za-z0-9]+)*|[^\s]/gu) || [text];
    const chunks: { text: string; vertical: boolean }[] = [];
    let offset = 0;
    // A few glyphs per phrase, the way a hand writes on a fogged pane: horizontal groups of
    // three or four, vertical ones of two or three. No phrase is ever a single glyph.
    while (offset < tokens.length) {
      const index = chunks.length;
      const remaining = tokens.length - offset;
      if (remaining === 1) {
        const previous = chunks[chunks.length - 1];
        if (previous) {
          previous.text += tokens[offset];
          offset += 1;
          break;
        }
      }
      const han = tokens.slice(offset, offset + 4).every(t => /^\p{Script=Han}$/u.test(t));
      const vertical = han && remaining >= 2 && random(props.active * 17 + index) > .62;
      const base = vertical ? 2 : 3;
      let count = Math.min(remaining, base + Math.floor(random(props.active * 19 + index) * 2));
      if (remaining - count === 1) count = count > base ? count - 1 : count + 1;
      count = Math.min(count, remaining);
      const part = tokens.slice(offset, offset + count);
      chunks.push({ text: part.join(' ').replace(/([^\x00-\x7F]) | ([^\x00-\x7F])/g, '$1$2'),
        vertical: vertical && count <= 3 });
      offset += count;
    }
    const regions = [{ x: w * .06, y: h * .1, width: w * .88, height: h * .7 }];
    while (regions.length < chunks.length) {
      const largest = regions.reduce((best, box, i) => box.width * box.height > regions[best].width * regions[best].height ? i : best, 0);
      const box = regions.splice(largest, 1)[0];
      const fraction = .36 + random(props.active * 43 + regions.length) * .28;
      if (box.width / box.height > 1.25) {
        regions.push({ ...box, width: box.width * fraction },
          { ...box, x: box.x + box.width * fraction, width: box.width * (1 - fraction) });
      } else {
        regions.push({ ...box, height: box.height * fraction },
          { ...box, y: box.y + box.height * fraction, height: box.height * (1 - fraction) });
      }
    }
    let characterOffset = 0;
    chunks.forEach((fragment, index) => {
      const chunk = fragment.text;
      const vertical = fragment.vertical;
      const seed = props.active * 31 + index * 7;
      const region = regions[index];
      const family = glassFonts[(Math.floor(random(props.active + 9) * glassFonts.length) + index) % glassFonts.length];
      const weight = index % 2 ? 600 : 700;
      const characters = Array.from(chunk);
      // A phrase sits on one line; a vertical fragment stacks one glyph per row.
      const rows = wrapRows(characters, vertical ? 1 : characters.length);
      const rowCount = rows.length;
      // Stacked glyphs sit closer than lines of running text, which buys the column height.
      const lineHeight = vertical ? 1.06 : 1.2;
      let size = h * (.3 + random(seed + 3) * .04);
      const longestRow = () => rows.reduce((best, row) => Math.max(best, measureWidth(mask, row.join(''))), 0);
      mask.font = `${weight} ${size}px ${family}`;
      size *= Math.min(1,
        region.width * .92 / Math.max(1, longestRow()),
        region.height * .88 / (rowCount * size * lineHeight));
      // How large the whole line reads, then the step that keeps neighbouring groups apart.
      size *= .7 * [1, .86, .74][Math.floor(random(seed + 4) * 3)];
      mask.font = `${weight} ${size}px ${family}`;
      const textWidth = Math.max(longestRow(), size);
      const textHeight = rowCount * size * lineHeight;
      const x = region.x + region.width * .06 + Math.max(0, region.width * .88 - textWidth) * random(seed + 1);
      const y = region.y + region.height * .06 + Math.max(0, region.height * .88 - textHeight) * random(seed + 2);
      mask.save();
      mask.translate(x, y);
      mask.font = `${weight} ${size}px ${family}`;
      mask.textBaseline = 'top';
      mask.fillStyle = '#fff';
      const fragmentStart = characterOffset;
      rows.forEach((row, rowIndex) => {
        const cy = rowIndex * size * lineHeight;
        let cursor = 0;
        row.forEach(char => {
          const glyphIndex = characterOffset;
          if (!/\s/u.test(char)) characterOffset++;
          const written = reducedMotion.matches ? 1 : Math.min(1, Math.max(0, (age / 1000 - glyphIndex * step) / entrance));
          const advance = measureWidth(mask, char);
          const cx = cursor;
          cursor += advance;
          if (!/\s/u.test(char) && written > 0 && written < 1) {
            writingLight = {
              x: (x + cx + advance * .5) / w * viewWidth,
              y: (y + cy + size * .5) / h * sceneHeight,
              radius: Math.max(95, size / h * sceneHeight * 1.65),
              strength: Math.min(1, written * 5, (1 - written) * 5),
            };
          }
          if (!written) return;
          mask.save();
          if (written < 1) {
            // Continuous brush sweeps approximate finger writing, not font stroke order.
            const bands = 6;
            const travel = written * bands;
            mask.beginPath();
            for (let band = 0; band < bands; band++) {
              const fraction = Math.min(1, Math.max(0, travel - band));
              const extent = (advance + size * .12) * fraction;
              const left = band % 2 ? cx + advance + size * .06 - extent : cx - size * .06;
              mask.rect(left, cy + band * size / bands, extent, size / bands + 1);
            }
            mask.clip();
          }
          mask.fillText(char, cx, cy);
          mask.restore();
        });
      });
      // Water keeps running after the writing finishes, leaving uneven long trails.
      const finishedAt = ((Math.max(fragmentStart, characterOffset - 1)) * step + entrance) * 1000;
      if (index % 2 === 0 && (reducedMotion.matches || age >= finishedAt)) {
        const bottom = rowCount * size * lineHeight;
        const flow = reducedMotion.matches ? 1 : Math.min(1, Math.max(0, (age - finishedAt) / 3200));
        const available = Math.max(0, h * .94 - y - bottom);
        const length = Math.min(available, h * (.12 + random(seed + 41) * .38)) * Math.sqrt(flow);
        mask.lineWidth = Math.max(1, size * (.025 + random(seed + 42) * .025));
        mask.lineCap = 'round';
        mask.strokeStyle = '#ffffff90';
        mask.beginPath();
        mask.moveTo(size * .4, bottom + 3);
        mask.bezierCurveTo(size * .48, bottom + length * .3,
          size * .28, bottom + length * .7, size * .38, bottom + Math.max(3, length));
        mask.stroke();
      }
      mask.restore();
    });
  }
  if (clearLetters.width !== w || clearLetters.height !== h) {
    clearLetters.width = w;
    clearLetters.height = h;
  }
  const letters = clearLetters.getContext('2d')!;
  letters.clearRect(0, 0, w, h);
  letters.globalCompositeOperation = 'source-over';
  letters.drawImage(windowScene, 0, 0);
  // Keep the moving street visible inside the strokes, but limit bright details
  // so the glyph silhouette remains readable against the condensation.
  letters.fillStyle = '#050810a6';
  letters.fillRect(0, 0, w, h);
  letters.globalCompositeOperation = 'destination-in';
  const covering = retiredLetters && !reducedMotion.matches
    ? Math.min(1, Math.max(0, (elapsed - retiredAt) / coverDuration))
    : 1;
  if (retiredLetters && covering < 1) {
    const union = layoutCanvas(letterUnion, w, h);
    letterUnion = union;
    const unionCtx = union.getContext('2d')!;
    unionCtx.drawImage(lyricMask, 0, 0);
    const cover = layoutCanvas(letterCover, w, h);
    letterCover = cover;
    const coverCtx = cover.getContext('2d')!;
    coverCtx.globalCompositeOperation = 'source-over';
    coverCtx.drawImage(retiredLetters, 0, 0);
    coverCtx.globalCompositeOperation = 'destination-out';
    waterCover(coverCtx, w, h, covering, props.active * 13 + 5);
    coverCtx.globalCompositeOperation = 'source-over';
    unionCtx.drawImage(cover, 0, 0);
    letters.drawImage(union, 0, 0);
  } else {
    letterUnion = undefined;
    letterCover = undefined;
    retiredLetters = undefined;
    letters.drawImage(lyricMask, 0, 0);
  }
  letters.globalCompositeOperation = 'source-over';
  if (writingLight && !reducedMotion.matches) drawWritingLight(ctx, viewWidth, writingLight);
  // Light falls on the surrounding mist; the cleared lettering stays dark.
  ctx.save();
  if (props.glowColor && (props.glowPerCharacter || reducedMotion.matches || age >= writeDuration)) {
    ctx.shadowColor = props.glowColor;
    ctx.shadowBlur = 14;
  }
  ctx.drawImage(clearLetters, 0, 0, viewWidth, sceneHeight);
  ctx.restore();
}

function drawWritingLight(ctx: CanvasRenderingContext2D, _viewWidth: number,
  target: { x: number; y: number; radius: number; strength: number }): void {
  // A distant window moves with the skyline; the beam widens toward the wet glass.
  const sourceX = ((700 - elapsed * 12) % cityWidth + cityWidth) % cityWidth;
  const sourceY = 285;
  const angle = Math.atan2(target.y - sourceY, target.x - sourceX);
  const nx = -Math.sin(angle) * target.radius;
  const ny = Math.cos(angle) * target.radius;
  ctx.save();
  ctx.globalCompositeOperation = 'screen';
  ctx.globalAlpha = target.strength;
  const beam = ctx.createLinearGradient(sourceX, sourceY, target.x, target.y);
  beam.addColorStop(0, '#dceaff02');
  beam.addColorStop(.6, '#dceaff05');
  beam.addColorStop(1, '#e4edff00');
  ctx.fillStyle = beam;
  ctx.filter = 'blur(10px)';
  ctx.beginPath();
  ctx.moveTo(sourceX, sourceY);
  ctx.lineTo(target.x + nx, target.y + ny);
  ctx.quadraticCurveTo(target.x + Math.cos(angle) * target.radius, target.y + Math.sin(angle) * target.radius,
    target.x - nx, target.y - ny);
  ctx.closePath();
  ctx.fill();
  ctx.filter = 'none';
  const radius = target.radius * 1.45;
  const spot = ctx.createRadialGradient(target.x, target.y, 0, target.x, target.y, radius);
  spot.addColorStop(0, 'rgba(242,247,255,.36)');
  spot.addColorStop(.45, 'rgba(230,239,255,.32)');
  spot.addColorStop(.7, 'rgba(220,232,255,.23)');
  spot.addColorStop(.88, 'rgba(215,228,255,.08)');
  spot.addColorStop(1, 'rgba(215,228,255,0)');
  ctx.fillStyle = spot;
  ctx.beginPath();
  ctx.arc(target.x, target.y, radius, 0, Math.PI * 2);
  ctx.fill();
  glow(ctx, sourceX, sourceY, 20, '215,230,255', .35);
  ctx.restore();
}

function createCondensation(): HTMLCanvasElement {
  const texture = document.createElement('canvas');
  texture.width = 384;
  texture.height = 216;
  const ctx = texture.getContext('2d')!;
  const pixels = ctx.createImageData(texture.width, texture.height);
  for (let y = 0; y < texture.height; y++) {
    for (let x = 0; x < texture.width; x++) {
      const density = .5 + Math.sin(x * .025 + Math.sin(y * .035)) * .19 + Math.cos(y * .04 - x * .012) * .15;
      const grain = random(y * texture.width + x);
      const index = (y * texture.width + x) * 4;
      pixels.data[index] = 111 + grain * 10;
      pixels.data[index + 1] = 121 + grain * 10;
      pixels.data[index + 2] = 134 + grain * 10;
      pixels.data[index + 3] = 30 + density * 94 + grain * 15;
    }
  }
  ctx.putImageData(pixels, 0, 0);
  return texture;
}

function drawCondensation(ctx: CanvasRenderingContext2D, element: HTMLCanvasElement, viewWidth: number): number {
  if (!windowScene || !condensation) return 0;
  const snapshotContext = windowScene.getContext('2d', { alpha: false });
  if (!snapshotContext) return 0;
  const sampling = Math.min(1, 960 / viewWidth, 540 / sceneHeight);
  const width = Math.max(1, Math.round(viewWidth * sampling));
  const height = Math.max(1, Math.round(sceneHeight * sampling));
  if (windowScene.width !== width || windowScene.height !== height) {
    windowScene.width = width;
    windowScene.height = height;
  }
  snapshotContext.filter = 'brightness(1.65) saturate(1.15)';
  snapshotContext.drawImage(element, 0, 0, width, height);
  snapshotContext.filter = 'none';
  ctx.save();
  ctx.filter = 'blur(11px)';
  ctx.drawImage(windowScene, 0, 0, viewWidth, sceneHeight);
  ctx.filter = 'none';
  ctx.drawImage(condensation, 0, 0, viewWidth, sceneHeight);
  ctx.restore();
  return sampling;
}

function sampleCustomBackdrop(media: HTMLImageElement | HTMLVideoElement, viewWidth: number): void {
  const picture = windowScene;
  if (!picture) return;
  const sourceWidth = media instanceof HTMLVideoElement ? media.videoWidth : media.naturalWidth;
  const sourceHeight = media instanceof HTMLVideoElement ? media.videoHeight : media.naturalHeight;
  if (!sourceWidth || !sourceHeight) return;
  const sampling = Math.min(1, 960 / viewWidth, 540 / sceneHeight);
  const width = Math.max(1, Math.round(viewWidth * sampling));
  const height = Math.max(1, Math.round(sceneHeight * sampling));
  if (picture.width !== width) picture.width = width;
  if (picture.height !== height) picture.height = height;
  const snapshot = picture.getContext('2d', { alpha: false });
  if (!snapshot) return;
  const scale = Math.max(width / sourceWidth, height / sourceHeight);
  const drawnWidth = sourceWidth * scale;
  const drawnHeight = sourceHeight * scale;
  snapshot.clearRect(0, 0, width, height);
  snapshot.drawImage(media, (width - drawnWidth) / 2, (height - drawnHeight) / 2, drawnWidth, drawnHeight);
}

function random(seed: number): number {
  const value = Math.sin(seed * 127.1 + 31.7) * 43758.5453;
  return value - Math.floor(value);
}

function glow(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number, color: string, alpha: number): void {
  const light = ctx.createRadialGradient(x, y, 0, x, y, radius);
  light.addColorStop(0, `rgba(${color},${alpha})`);
  light.addColorStop(.2, `rgba(${color},${alpha * .4})`);
  light.addColorStop(1, `rgba(${color},0)`);
  ctx.fillStyle = light;
  ctx.fillRect(x - radius, y - radius, radius * 2, radius * 2);
}

function createSkyline(): HTMLCanvasElement {
  const layer = document.createElement('canvas');
  layer.width = cityWidth;
  layer.height = sceneHeight;
  const ctx = layer.getContext('2d')!;
  for (let index = 0, x = 0; x < cityWidth; index++) {
    const width = 58 + random(index + 10) * 90;
    const top = 150 + random(index + 63) * 240;
    const shade = Math.round(18 + random(index) * 13);
    ctx.fillStyle = `rgb(${shade * .65},${shade},${shade * 1.23})`;
    ctx.fillRect(x, top, width, 525 - top);
    ctx.fillStyle = '#162630';
    if (index % 3 === 0) ctx.fillRect(x + width * .3, top - 14, width * .45, 14);
    if (index % 7 === 0) ctx.fillRect(x + width * .52, top - 37, 2, 37);
    for (let row = 0; row < (525 - top) / 12; row++) {
      for (let column = 0; column < (width - 8) / 10; column++) {
        const key = index * 791 + row * 43 + column * 19;
        if (random(key) < .61) continue;
        const warm = random(key + 7) > .3;
        ctx.fillStyle = warm ? `rgba(222,187,132,${.12 + random(key + 5) * .32})` : 'rgba(132,185,198,.25)';
        ctx.fillRect(x + 5 + column * 10, top + 9 + row * 12, 3, 5);
      }
    }
    x += width + 6 + random(index + 59) * 17;
  }
  const haze = ctx.createLinearGradient(0, 300, 0, 560);
  haze.addColorStop(0, '#15252b00');
  haze.addColorStop(1, '#263b44c0');
  ctx.fillStyle = haze;
  ctx.fillRect(0, 300, cityWidth, 270);
  return layer;
}

function createMarket(): HTMLCanvasElement {
  const layer = document.createElement('canvas');
  layer.width = marketWidth;
  layer.height = sceneHeight;
  const ctx = layer.getContext('2d')!;
  const colors = ['239,166,89', '101,195,191', '227,104,81', '221,194,136'];
  const signs = ['夜市', '热汤', '小吃', '便利商店', '面馆', '深夜食堂'];
  for (let index = 0, x = 0; x < marketWidth; index++) {
    const width = Math.min(190 + random(index + 308) * 100, marketWidth - x);
    const roof = 421 + random(index + 18) * 57;
    const color = colors[index % colors.length];
    ctx.fillStyle = '#101c23';
    ctx.fillRect(x, roof, width - 4, 650 - roof);
    ctx.fillStyle = '#263035';
    ctx.fillRect(x + 4, roof, width - 12, 6);
    ctx.fillStyle = '#142126';
    ctx.fillRect(x + 8, roof + 12, width - 20, 32);
    ctx.font = '500 17px sans-serif';
    ctx.textAlign = 'center';
    ctx.fillStyle = `rgba(${color},.85)`;
    ctx.shadowColor = `rgb(${color})`;
    ctx.shadowBlur = 10;
    ctx.fillText(signs[index % signs.length], x + width / 2, roof + 35);
    ctx.shadowBlur = 0;
    const interior = ctx.createLinearGradient(0, roof + 50, 0, 650);
    interior.addColorStop(0, `rgba(${color},.29)`);
    interior.addColorStop(1, `rgba(${color},.045)`);
    ctx.fillStyle = interior;
    ctx.fillRect(x + 14, roof + 50, width - 32, 142);
    for (let post = x + 14; post < x + width - 12; post += 54) {
      ctx.fillStyle = '#0e181ddd';
      ctx.fillRect(post, roof + 48, 4, 155);
    }
    ctx.fillStyle = index % 2 ? '#24423f' : '#4c302c';
    ctx.beginPath();
    ctx.moveTo(x - 3, roof + 55);
    ctx.lineTo(x + width + 3, roof + 55);
    ctx.lineTo(x + width + 12, roof + 77);
    ctx.lineTo(x - 12, roof + 77);
    ctx.fill();
    glow(ctx, x + width * .5, roof + 57, 98, color, .16);
    // Wet asphalt reflects the shop lights in broken, narrowing streaks.
    for (let streak = 0; streak < 45; streak++) {
      const seed = index * 117 + streak;
      const y = 653 + random(seed + 16) * 226;
      const spread = 18 + (y - 653) * .25;
      const center = x + width / 2 + (random(seed + 21) - .5) * spread * 2;
      ctx.fillStyle = `rgba(${color},${(1 - (y - 653) / 280) * (.035 + random(seed) * .12)})`;
      ctx.fillRect(center - spread / 2, y, spread * (.3 + random(seed + 8)), 1 + random(seed + 9) * 3);
    }
    if (index % 2 === 0) {
      const lantern = x + width * .8;
      ctx.fillStyle = '#bb5d32';
      ctx.beginPath();
      ctx.ellipse(lantern, roof + 96, 9, 13, 0, 0, Math.PI * 2);
      ctx.fill();
      glow(ctx, lantern, roof + 96, 45, '255,137,67', .18);
    }
    ctx.fillStyle = '#071116';
    for (let person = 0; person < 2; person++) {
      const px = x + 40 + random(index * 7 + person) * (width - 80);
      const py = 602 + random(index + person + 9) * 19;
      ctx.beginPath();
      ctx.arc(px, py - 13, 4, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillRect(px - 4, py - 8, 8, 18);
      ctx.beginPath();
      ctx.ellipse(px + 4, py - 24, 19, 9, 0, Math.PI, Math.PI * 2);
      ctx.fill();
    }
    x += width;
  }
  return layer;
}

const droplets = Array.from({ length: 135 }, (_, index) => ({
  x: random(index * 11 + 19),
  y: random(index * 13 + 80),
  radius: 1.2 + random(index * 7 + 27) ** 2 * 5.4,
  speed: index % 5 === 0 ? 8 + random(index + 9) * 13 : 0,
  length: 10 + random(index + 29) * 44,
}));

const rivulets = Array.from({ length: 32 }, (_, index) => ({
  x: random(index * 37 + 1201),
  phase: random(index * 41 + 1023),
  length: 100 + random(index * 29 + 1107) ** .7 * 440,
  width: 1.6 + random(index * 17 + 1081) * 4.5,
  speed: 22 + random(index * 23 + 1009) * 48,
  seed: index * 31 + 1051,
  bend: 1.5 + random(index * 31 + 1051) * 3,
  turnSpacing: 35 + random(index * 43 + 1063) * 55,
}));

function rivuletX(stream: (typeof rivulets)[number], y: number, viewWidth: number, cycleIndex: number): number {
  const position = y / stream.turnSpacing;
  const segment = Math.floor(position);
  const t = position - segment;
  const eased = t * t * (3 - 2 * t);
  const seed = stream.seed + cycleIndex * 7919;
  const from = random(seed + segment * 67) * 2 - 1;
  const to = random(seed + (segment + 1) * 67) * 2 - 1;
  const amplitude = Math.min(stream.bend, stream.width * .8, viewWidth * .008);
  const margin = amplitude + stream.width + 2;
  const origin = margin + stream.x * Math.max(0, viewWidth - margin * 2);
  return origin + (from + (to - from) * eased) * amplitude;
}

function drawRivulets(ctx: CanvasRenderingContext2D, viewWidth: number): void {
  const paths = new Path2D();
  const edges = new Path2D();
  const count = Math.min(rivulets.length, Math.max(12, Math.round(viewWidth / 55)));
  for (const stream of rivulets.slice(0, count)) {
    const cycle = sceneHeight + stream.length + 120;
    // The complete tail leaves the screen before this stream restarts above it.
    const travel = elapsed * stream.speed + Math.sin(elapsed * .65 + stream.phase * 8) * 9;
    const distance = stream.phase * cycle + travel;
    const cycleIndex = Math.floor(distance / cycle);
    const head = distance % cycle - 35;
    const tail = head - stream.length;
    const r = stream.width;
    // The path is anchored to the glass. Only its wet head and tail advance,
    // so bends stay in place instead of wobbling randomly between frames.
    const steps = Math.ceil(stream.length / 7);
    const points = Array.from({ length: steps + 1 }, (_, i) => {
      const y = tail + stream.length * i / steps;
      return { x: rivuletX(stream, y, viewWidth, cycleIndex), y, radius: r * Math.min(1, i / steps * 5) };
    });
    paths.moveTo(points[0].x, tail);
    for (const point of points) paths.lineTo(point.x - point.radius, point.y);
    const tip = points[steps];
    paths.quadraticCurveTo(tip.x, head + r * 3, tip.x + r, head);
    for (let i = steps; i >= 0; i--) paths.lineTo(points[i].x + points[i].radius, points[i].y);
    paths.closePath();
    edges.moveTo(points[0].x, tail);
    for (const point of points) edges.lineTo(point.x + point.radius, point.y);
  }
  ctx.save();
  ctx.clip(paths);
  // Clear channels in the condensation reveal the sharp street behind the glass.
  if (windowScene) ctx.drawImage(windowScene, 0, 0, viewWidth, sceneHeight);
  ctx.fillStyle = '#070d184d';
  ctx.fillRect(0, 0, viewWidth, sceneHeight);
  ctx.restore();
  ctx.save();
  ctx.strokeStyle = '#d4e4ee30';
  ctx.lineWidth = .75;
  ctx.stroke(edges);
  ctx.restore();
}

function tileLayer(ctx: CanvasRenderingContext2D, layer: HTMLCanvasElement, distance: number, viewWidth: number): void {
  const offset = distance % layer.width;
  for (let x = -offset; x < viewWidth; x += layer.width) ctx.drawImage(layer, x, 0);
}

function draw(now: number): void {
  if (now - lastFrame < 1000 / 30 - 1) return;
  const element = canvas.value;
  if (!element || !context || !skyline || !market) return;
  const width = element.clientWidth, height = element.clientHeight;
  if (!width || !height) return;
  const delta = lastFrame ? Math.min(80, now - lastFrame) : 0;
  lastFrame = now;
  if (!reducedMotion.matches) elapsed += delta / 1000;
  const ratio = themePixelRatio(width, height, isMobile);
  const pixelWidth = Math.round(width * ratio), pixelHeight = Math.round(height * ratio);
  const resized = element.width !== pixelWidth || element.height !== pixelHeight;
  if (reducedMotion.matches && staticRendered && !resized) return;
  if (resized) { element.width = pixelWidth; element.height = pixelHeight; }
  const ctx = context;
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, width, height);
  const scale = height / sceneHeight;
  const viewWidth = width / scale;
  ctx.save();
  ctx.scale(scale, scale);
  if (props.backgroundMedia) {
    if (!props.backgroundOnly && currentLine.value) {
      sampleCustomBackdrop(props.backgroundMedia, viewWidth);
      drawGlassLyrics(ctx, viewWidth);
    }
    ctx.restore();
    staticRendered = reducedMotion.matches;
    return;
  }
  const sky = ctx.createLinearGradient(0, 0, 0, sceneHeight);
  sky.addColorStop(0, '#080f1a');
  sky.addColorStop(.47, '#283b47');
  sky.addColorStop(.7, '#17272e');
  sky.addColorStop(1, '#090f17');
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, viewWidth, sceneHeight);
  tileLayer(ctx, skyline, Math.max(0, elapsed) * 12, viewWidth);
  const road = ctx.createLinearGradient(0, 620, 0, sceneHeight);
  road.addColorStop(0, '#192b32');
  road.addColorStop(1, '#0a141e');
  ctx.fillStyle = road;
  ctx.fillRect(0, 635, viewWidth, 265);
  ctx.save();
  ctx.filter = 'blur(1.1px)';
  tileLayer(ctx, market, Math.max(0, elapsed) * 58, viewWidth);
  ctx.restore();
  // Nearest poles pass much faster than the buildings beyond the road.
  const poleGap = 760;
  const travel = Math.max(0, elapsed) * 135;
  for (let x = -(travel % poleGap); x < viewWidth + poleGap; x += poleGap) {
    const lampX = x + 172, lampY = 251;
    ctx.strokeStyle = '#0c151df2';
    ctx.lineWidth = 6;
    ctx.beginPath();
    ctx.moveTo(x + 126, 735);
    ctx.lineTo(x + 126, 265);
    ctx.quadraticCurveTo(x + 126, 243, lampX, lampY);
    ctx.stroke();
    glow(ctx, lampX, lampY, 130, '255,207,145', .24);
    ctx.fillStyle = '#ffe5b8';
    ctx.fillRect(lampX - 12, lampY, 25, 3);
    ctx.save();
    ctx.translate(lampX, 743);
    ctx.scale(1, .19);
    glow(ctx, 0, 0, 135, '243,184,113', .32);
    ctx.restore();
  }
  const sampling = drawCondensation(ctx, element, viewWidth);
  drawRivulets(ctx, viewWidth);
  drawGlassLyrics(ctx, viewWidth);
  // A faint bus interior reflection stays fixed on the glass as the street moves.
  ctx.save();
  ctx.rotate(-.035);
  const reflection = ctx.createLinearGradient(0, 28, 0, 95);
  reflection.addColorStop(0, '#ffffff00');
  reflection.addColorStop(.45, '#c9d8c608');
  reflection.addColorStop(.55, '#c9d8c60d');
  reflection.addColorStop(1, '#ffffff00');
  ctx.fillStyle = reflection;
  ctx.fillRect(viewWidth * .14, 28, viewWidth * .72, 67);
  ctx.restore();
  for (const drop of droplets) {
    const x = drop.x * viewWidth;
    const y = (drop.y * 1000 + Math.max(0, elapsed) * drop.speed) % 1000 - 50;
    const highlight = .13 + .08 * Math.sin(x * .006 - Math.max(0, elapsed) * .35);
    ctx.strokeStyle = `rgba(159,192,203,${highlight * .7})`;
    ctx.lineWidth = .8;
    ctx.beginPath();
    ctx.moveTo(x + drop.radius * .3, y - drop.length);
    ctx.quadraticCurveTo(x - 2, y - drop.length * .4, x, y);
    ctx.stroke();
    if (windowScene && sampling && y > 0 && y < sceneHeight) {
      const radius = drop.radius * 1.7;
      const sampleX = Math.max(0, Math.min(windowScene.width - radius * sampling * 2, (x - radius - 2) * sampling));
      const sampleY = Math.max(0, Math.min(windowScene.height - radius * sampling * 2, (y - radius + 2) * sampling));
      ctx.save();
      ctx.beginPath();
      ctx.ellipse(x, y, drop.radius, drop.radius * 1.45, -.13, 0, Math.PI * 2);
      ctx.clip();
      ctx.drawImage(windowScene, sampleX, sampleY, radius * sampling * 2, radius * sampling * 2,
        x - radius, y - radius, radius * 2, radius * 2);
      ctx.restore();
    }
    ctx.fillStyle = '#050e1850';
    ctx.beginPath();
    ctx.ellipse(x, y, drop.radius, drop.radius * 1.45, -.13, 0, Math.PI * 2);
    ctx.fill();
    ctx.strokeStyle = `rgba(207,227,232,${highlight})`;
    ctx.stroke();
    ctx.fillStyle = '#e0edf13b';
    ctx.fillRect(x + drop.radius * .25, y + drop.radius * .6, .8, 1.2);
  }
  const vignette = ctx.createRadialGradient(viewWidth * .5, 410, 30, viewWidth * .5, 410, Math.max(viewWidth * .73, 650));
  vignette.addColorStop(0, '#02060b00');
  vignette.addColorStop(1, '#02060b65');
  ctx.fillStyle = vignette;
  ctx.fillRect(0, 0, viewWidth, sceneHeight);
  ctx.restore();
  staticRendered = reducedMotion.matches;
}

const loop = useThemeLoop(draw, { fps: 30, isBackground: () => props.backgroundOnly });

onMounted(() => {
  context = canvas.value?.getContext('2d') ?? null;
  skyline = createSkyline();
  market = createMarket();
  condensation = createCondensation();
  windowScene = document.createElement('canvas');
  lyricMask = document.createElement('canvas');
  clearLetters = document.createElement('canvas');
  loop.start();
});
onBeforeUnmount(() => {
  loop.stop();
  if (skyline) skyline.width = skyline.height = 0;
  if (market) market.width = market.height = 0;
  if (condensation) condensation.width = condensation.height = 0;
  if (windowScene) windowScene.width = windowScene.height = 0;
  if (lyricMask) lyricMask.width = lyricMask.height = 0;
  if (clearLetters) clearLetters.width = clearLetters.height = 0;
});
</script>

<template>
  <div class="theme-background-surface absolute inset-0 h-full w-full overflow-hidden bg-[#080f1a]">
    <canvas ref="canvas" class="pointer-events-none absolute inset-0 h-full w-full" aria-hidden="true"></canvas>
    <button v-if="!backgroundOnly && currentLine" type="button"
      class="sr-only focus:not-sr-only focus:absolute focus:bottom-24 focus:left-1/2 focus:-translate-x-1/2"
      @click="emit('seek', currentLine.time)">{{ currentLine.text }}</button>
  </div>
</template>
