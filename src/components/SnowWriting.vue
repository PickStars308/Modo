<template>
  <div ref="containerRef" class="snow-writing-theme absolute inset-0 overflow-hidden select-none bg-black">
    <div class="absolute inset-0 z-1 bg-black" />
    <canvas ref="snowGroundCanvasRef" class="pointer-events-none absolute inset-0 z-2" />
    <canvas ref="fallingSnowCanvasRef" class="pointer-events-none absolute inset-0 z-3" />
  </div>
</template>

<script setup>
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { isMobile } from '../lib/platform';
import { themePixelRatio, useThemeLoop } from '../lib/themeAnimation';

const props = defineProps({
  backgroundOnly: { type: Boolean, default: false },
  lines: { type: Array, default: () => [] },
  active: { type: Number, default: 0 },
  time: { type: Number, default: undefined },
  trackDuration: { type: Number, default: undefined },
});

const containerRef = ref(null);
const snowGroundCanvasRef = ref(null);
const fallingSnowCanvasRef = ref(null);

const snowState = ref('burying');
const currentLyric = computed(() => (props.lines?.[props.active]?.text ?? '').trim());

let width = 0;
let height = 0;
let groundCtx = null;
let fallingCtx = null;
let ratio = 1;
let resizeObserver = null;

let baseSnowSnapshot = null;

const flakeSprites = [];
const fallingFlakes = [];
const MAX_FALLING_FLAKES = 85;

let buryStartTime = 0;
const BURY_DURATION_FULL = 3800;

const MELT_LEAD = 8;
const MELT_DURATION = 3400;
let meltStartTime = 0;

let activeText = '';
let strokeSegments = [];
let totalStrokePoints = 0;
let writtenPointsCount = 0;
let currentSegmentIdx = 0;
let currentPointIdx = 0;
let brushWidth = 22;
let lineStartTime = 0;
let lineWriteDuration = 2200;

const createSnowflakeSprites = () => {
  flakeSprites.length = 0;
  for (let variant = 0; variant < 2; variant++) {
    const size = 64;
    const c = document.createElement('canvas');
    c.width = size;
    c.height = size;
    const ctx = c.getContext('2d');

    ctx.save();
    ctx.translate(size / 2, size / 2);
    ctx.strokeStyle = '#ffffff';
    ctx.lineCap = 'round';

    for (let i = 0; i < 6; i++) {
      ctx.rotate(Math.PI / 3);
      ctx.lineWidth = variant === 0 ? 2.2 : 1.8;
      ctx.beginPath();
      ctx.moveTo(0, 0);
      ctx.lineTo(0, -24);
      ctx.stroke();

      const forks = variant === 0 ? [9, 16, 21] : [10, 18];
      forks.forEach((pos, idx) => {
        const len = (forks.length - idx) * 2.6 + 2.5;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.moveTo(0, -pos);
        ctx.lineTo(-len * 0.72, -pos - len * 0.72);
        ctx.moveTo(0, -pos);
        ctx.lineTo(len * 0.72, -pos - len * 0.72);
        ctx.stroke();
      });
    }

    ctx.fillStyle = '#ffffff';
    ctx.beginPath();
    ctx.arc(0, 0, 2.5, 0, Math.PI * 2);
    ctx.fill();
    ctx.restore();
    flakeSprites.push(c);
  }
};

const initCanvas = () => {
  if (!containerRef.value) return;
  const nextWidth = containerRef.value.clientWidth;
  const nextHeight = containerRef.value.clientHeight;
  if (!nextWidth || !nextHeight) return;
  // A high-DPR phone would otherwise allocate 9× the pixels of the CSS box, which is what
  // made this theme hot: the snow is soft, so a capped ratio looks identical and costs a
  // fraction of the fill rate.
  const nextRatio = themePixelRatio(nextWidth, nextHeight, isMobile);
  if (nextWidth === width && nextHeight === height && nextRatio === ratio && groundCtx) return;

  width = nextWidth;
  height = nextHeight;
  ratio = nextRatio;

  [snowGroundCanvasRef.value, fallingSnowCanvasRef.value].forEach((canvas) => {
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    canvas.style.width = `${width}px`;
    canvas.style.height = `${height}px`;
  });

  groundCtx = snowGroundCanvasRef.value.getContext('2d');
  fallingCtx = fallingSnowCanvasRef.value.getContext('2d');
  groundCtx.scale(ratio, ratio);
  fallingCtx.scale(ratio, ratio);
};

const captureBaseSnowSnapshot = () => {
  if (!snowGroundCanvasRef.value) return;
  const snap = document.createElement('canvas');
  snap.width = snowGroundCanvasRef.value.width;
  snap.height = snowGroundCanvasRef.value.height;
  const snapCtx = snap.getContext('2d');
  snapCtx.drawImage(snowGroundCanvasRef.value, 0, 0);
  baseSnowSnapshot = snap;
};

const restoreCleanSnowGround = () => {
  if (!groundCtx || !baseSnowSnapshot || !snowGroundCanvasRef.value) return;
  const targetW = snowGroundCanvasRef.value.width;
  const targetH = snowGroundCanvasRef.value.height;
  groundCtx.save();
  groundCtx.setTransform(1, 0, 0, 1, 0, 0);
  groundCtx.globalCompositeOperation = 'source-over';
  groundCtx.clearRect(0, 0, targetW, targetH);
  groundCtx.drawImage(baseSnowSnapshot, 0, 0, targetW, targetH);
  groundCtx.restore();
};

const stampSnowPuff = (x, y, radius, alpha = 0.34) => {
  const grad = groundCtx.createRadialGradient(x, y, 0, x, y, radius);
  grad.addColorStop(0, `rgba(255, 255, 255, ${alpha})`);
  grad.addColorStop(0.55, `rgba(242, 245, 248, ${alpha * 0.62})`);
  grad.addColorStop(1, 'rgba(230, 235, 240, 0)');

  groundCtx.save();
  groundCtx.globalCompositeOperation = 'source-over';
  groundCtx.fillStyle = grad;
  groundCtx.beginPath();
  groundCtx.arc(x, y, radius, 0, Math.PI * 2);
  groundCtx.fill();
  groundCtx.restore();
};

const eraseSnowPuff = (x, y, radius, alpha = 0.42) => {
  const grad = groundCtx.createRadialGradient(x, y, 0, x, y, radius);
  grad.addColorStop(0, `rgba(0, 0, 0, ${alpha})`);
  grad.addColorStop(0.6, `rgba(0, 0, 0, ${alpha * 0.65})`);
  grad.addColorStop(1, 'rgba(0, 0, 0, 0)');

  groundCtx.save();
  groundCtx.globalCompositeOperation = 'destination-out';
  groundCtx.fillStyle = grad;
  groundCtx.beginPath();
  groundCtx.arc(x, y, radius, 0, Math.PI * 2);
  groundCtx.fill();
  groundCtx.restore();
};

const splitTextIntoLines = (text) => {
  const chars = Array.from(text);
  if (chars.length <= 7) return [text];

  const mid = Math.ceil(chars.length / 2);
  let splitIdx = mid;
  for (let offset = 0; offset <= 2; offset++) {
    if (mid + offset < chars.length && /[\s，。、！？,.!?]/.test(chars[mid + offset])) {
      splitIdx = mid + offset + 1;
      break;
    }
    if (mid - offset > 1 && /[\s，。、！？,.!?]/.test(chars[mid - offset])) {
      splitIdx = mid - offset + 1;
      break;
    }
  }
  const line1 = chars.slice(0, splitIdx).join('').trim();
  const line2 = chars.slice(splitIdx).join('').trim();
  return line2 ? [line1, line2] : [line1];
};

const buildRoundCarvePaths = (text) => {
  const displayStr = (text || '').trim();
  if (!displayStr || !width || !height) {
    strokeSegments = [];
    totalStrokePoints = 0;
    writtenPointsCount = 0;
    currentSegmentIdx = 0;
    currentPointIdx = 0;
    return 18;
  }

  const textLines = splitTextIntoLines(displayStr);
  const maxLineChars = Math.max(...textLines.map((l) => Array.from(l).length));

  const letterGapRatio = 0.24;
  const maxAllowedWidth = width * 0.86;
  const maxAllowedHeight = textLines.length > 1 ? height * 0.24 : height * 0.34;

  let fontSize = Math.min(
    maxAllowedHeight,
    maxAllowedWidth / Math.max(maxLineChars * (1 + letterGapRatio), 2.6),
  );
  fontSize = Math.max(46, Math.min(fontSize, 190));

  const fontFamily = '"PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", sans-serif';
  const offCanvas = document.createElement('canvas');
  offCanvas.width = width;
  offCanvas.height = height;
  const ctx = offCanvas.getContext('2d');

  ctx.font = `300 ${fontSize}px ${fontFamily}`;

  const widestMeasured = Math.max(
    ...textLines.map((line) => {
      const cs = Array.from(line);
      const wSum = cs.reduce((s, c) => s + ctx.measureText(c).width, 0);
      return wSum + fontSize * letterGapRatio * Math.max(0, cs.length - 1);
    }),
  );
  if (widestMeasured > maxAllowedWidth) {
    fontSize *= maxAllowedWidth / widestMeasured;
    ctx.font = `300 ${fontSize}px ${fontFamily}`;
  }

  const gap = fontSize * letterGapRatio;
  const lineHeight = fontSize * 1.32;
  const totalBlockHeight = lineHeight * textLines.length;
  const firstLineCenterY = height * 0.52 - totalBlockHeight / 2 + lineHeight / 2;

  const step = Math.max(3, Math.round(fontSize / 22));
  const allSegments = [];

  textLines.forEach((lineStr, lineIndex) => {
    const chars = Array.from(lineStr);
    const charWidths = chars.map((ch) => ctx.measureText(ch).width);
    const lineTotalW =
      charWidths.reduce((s, w) => s + w, 0) + gap * Math.max(0, chars.length - 1);

    let cursorX = (width - lineTotalW) / 2;
    const centerY = firstLineCenterY + lineIndex * lineHeight;

    for (let i = 0; i < chars.length; i++) {
      const ch = chars[i];
      const chW = charWidths[i];

      if (ch.trim()) {
        ctx.clearRect(0, 0, width, height);
        ctx.fillStyle = '#ffffff';
        ctx.textAlign = 'left';
        ctx.textBaseline = 'middle';
        ctx.fillText(ch, cursorX, centerY);

        const minX = Math.max(0, Math.floor(cursorX - 6));
        const maxX = Math.min(width, Math.ceil(cursorX + chW + 6));
        const minY = Math.max(0, Math.floor(centerY - fontSize * 0.75));
        const maxY = Math.min(height, Math.ceil(centerY + fontSize * 0.75));

        const imgData = ctx.getImageData(0, 0, width, height).data;
        const grid = new Map();

        for (let y = minY; y < maxY; y += step) {
          for (let x = minX; x < maxX; x += step) {
            if (imgData[(y * width + x) * 4 + 3] > 115) {
              const gx = Math.round(x / step);
              const gy = Math.round(y / step);
              grid.set(`${gx}:${gy}`, { x, y, gx, gy, visited: false });
            }
          }
        }

        const points = [...grid.values()].sort(
          (a, b) => a.y * 1.15 + a.x * 0.85 - (b.y * 1.15 + b.x * 0.85),
        );

        const findNeighbour = (p, radius) => {
          let best = null;
          let bestScore = Infinity;
          for (let dy = -radius; dy <= radius; dy++) {
            for (let dx = -radius; dx <= radius; dx++) {
              if (!dx && !dy) continue;
              const q = grid.get(`${p.gx + dx}:${p.gy + dy}`);
              if (!q || q.visited) continue;
              const dist = Math.hypot(dx, dy);
              const score = dist - dx * 0.1 - dy * 0.08;
              if (score < bestScore) {
                bestScore = score;
                best = q;
              }
            }
          }
          return best;
        };

        for (const start of points) {
          if (start.visited) continue;
          const stroke = [start];
          start.visited = true;
          let curr = start;
          for (;;) {
            const next = findNeighbour(curr, 3);
            if (!next) break;
            next.visited = true;
            stroke.push(next);
            curr = next;
          }
          allSegments.push(stroke);
        }
      }

      cursorX += chW + gap;
    }
  });

  strokeSegments = allSegments;
  totalStrokePoints = allSegments.reduce((sum, seg) => sum + seg.length, 0);
  writtenPointsCount = 0;
  currentSegmentIdx = 0;
  currentPointIdx = 0;

  return Math.max(8, Math.min(30, fontSize * 0.145));
};

const drawBuryFrame = (progress) => {
  const cx = width / 2;
  const cy = height / 2;
  const maxR = Math.hypot(cx, cy);
  const innerR = maxR * (1 - progress);

  for (let i = 0; i < 36; i++) {
    const angle = Math.random() * Math.PI * 2;
    const band =
      Math.random() > 0.25 ? Math.pow(Math.random(), 1.4) * 190 : Math.random() * (maxR - innerR);
    const r = innerR + band;
    const px = cx + Math.cos(angle) * r;
    const py = cy + Math.sin(angle) * r;
    if (px >= -40 && px <= width + 40 && py >= -40 && py <= height + 40) {
      stampSnowPuff(px, py, 16 + Math.random() * 24, 0.24 + Math.random() * 0.16);
    }
  }
};

const carveLyricStroke = (timestamp) => {
  if (!groundCtx || !totalStrokePoints || currentSegmentIdx >= strokeSegments.length) return;

  if (!lineStartTime) lineStartTime = timestamp;
  const elapsed = Math.max(0, timestamp - lineStartTime);
  const progress = Math.min(1, elapsed / Math.max(400, lineWriteDuration));
  const targetPoints = Math.ceil(totalStrokePoints * progress);

  if (targetPoints <= writtenPointsCount) return;

  groundCtx.save();
  groundCtx.globalCompositeOperation = 'destination-out';
  groundCtx.lineCap = 'round';
  groundCtx.lineJoin = 'round';
  groundCtx.lineWidth = brushWidth;
  groundCtx.shadowColor = '#000000';
  groundCtx.shadowBlur = 2;

  while (writtenPointsCount < targetPoints && currentSegmentIdx < strokeSegments.length) {
    const seg = strokeSegments[currentSegmentIdx];
    const p1 = seg[currentPointIdx];
    const p2 = seg[Math.min(currentPointIdx + 1, seg.length - 1)];

    groundCtx.beginPath();
    groundCtx.moveTo(p1.x, p1.y);
    groundCtx.lineTo(p2.x, p2.y);
    groundCtx.stroke();

    writtenPointsCount++;
    currentPointIdx++;
    if (currentPointIdx >= seg.length) {
      currentSegmentIdx++;
      currentPointIdx = 0;
    }
  }

  groundCtx.restore();
};

const drawMeltFrame = (progress) => {
  if (!groundCtx) return;
  const cx = width / 2;
  const cy = height / 2;
  const maxR = Math.hypot(cx, cy);
  const currentMeltR = maxR * progress;

  for (let i = 0; i < 42; i++) {
    const angle = Math.random() * Math.PI * 2;
    const band = Math.pow(Math.random(), 1.35) * 180;
    const r = Math.max(0, currentMeltR - band * 0.45 + (Math.random() - 0.5) * 60);
    if (r <= currentMeltR + 35) {
      const px = cx + Math.cos(angle) * r;
      const py = cy + Math.sin(angle) * r;
      if (px >= -40 && px <= width + 40 && py >= -40 && py <= height + 40) {
        eraseSnowPuff(px, py, 18 + Math.random() * 26, 0.32 + Math.random() * 0.24);
      }
    }
  }

  if (currentMeltR > 25) {
    groundCtx.save();
    groundCtx.globalCompositeOperation = 'destination-out';
    const coreR = Math.max(0, currentMeltR - 95);
    const grad = groundCtx.createRadialGradient(cx, cy, coreR * 0.7, cx, cy, currentMeltR + 15);
    grad.addColorStop(0, 'rgba(0, 0, 0, 1)');
    grad.addColorStop(0.75, 'rgba(0, 0, 0, 0.35)');
    grad.addColorStop(1, 'rgba(0, 0, 0, 0)');
    groundCtx.fillStyle = grad;
    groundCtx.beginPath();
    groundCtx.arc(cx, cy, currentMeltR + 15, 0, Math.PI * 2);
    groundCtx.fill();
    groundCtx.restore();
  }

  if (progress >= 1) {
    groundCtx.clearRect(0, 0, width, height);
    baseSnowSnapshot = null;
    snowState.value = 'melted';
  }
};

const spawnFallingFlake = (randomY = false) => {
  const isBig = Math.random() > 0.72;
  return {
    x: Math.random() * width,
    y: randomY ? Math.random() * height : -20 - Math.random() * 80,
    size: isBig ? 14 + Math.random() * 12 : 6 + Math.random() * 7,
    speedY: isBig ? 1.4 + Math.random() * 1.1 : 0.8 + Math.random() * 0.9,
    swayAmp: 0.4 + Math.random() * 0.8,
    swayFreq: 0.01 + Math.random() * 0.012,
    phase: Math.random() * Math.PI * 2,
    rotation: Math.random() * Math.PI * 2,
    rotSpeed: (Math.random() - 0.5) * 0.025,
    alpha: isBig ? 0.85 + Math.random() * 0.15 : 0.55 + Math.random() * 0.35,
    sprite: flakeSprites[Math.random() > 0.5 ? 0 : 1],
  };
};

const animate = (timestamp) => {
  if (!fallingCtx || !groundCtx) return;
  if (snowState.value === 'burying') {
    if (!buryStartTime) buryStartTime = timestamp;
    const progress = Math.min(1, (timestamp - buryStartTime) / BURY_DURATION_FULL);
    drawBuryFrame(progress);

    if (progress >= 1) {
      for (let c = 0; c < 25; c++) {
        const a = Math.random() * Math.PI * 2;
        const r = Math.random() * 75;
        stampSnowPuff(width / 2 + Math.cos(a) * r, height / 2 + Math.sin(a) * r, 22, 0.28);
      }
      captureBaseSnowSnapshot();
      snowState.value = 'ready';
      if (activeText) {
        brushWidth = buildRoundCarvePaths(activeText);
        lineStartTime = timestamp;
      }
    }
  } else if (snowState.value === 'ready') {
    carveLyricStroke(timestamp);
  } else if (snowState.value === 'melting') {
    drawMeltFrame(Math.min(1, (timestamp - meltStartTime) / MELT_DURATION));
  }

  fallingCtx.clearRect(0, 0, width, height);
  while (fallingFlakes.length < MAX_FALLING_FLAKES) {
    fallingFlakes.push(spawnFallingFlake(fallingFlakes.length < 45));
  }

  for (let i = 0; i < fallingFlakes.length; i++) {
    const f = fallingFlakes[i];
    f.y += f.speedY;
    f.x += Math.sin(f.y * f.swayFreq + f.phase) * f.swayAmp;
    f.rotation += f.rotSpeed;

    fallingCtx.save();
    fallingCtx.globalAlpha = f.alpha;
    fallingCtx.translate(f.x, f.y);
    fallingCtx.rotate(f.rotation);
    fallingCtx.drawImage(f.sprite, -f.size / 2, -f.size / 2, f.size, f.size);
    fallingCtx.restore();

    if (f.y > height + 30) {
      fallingFlakes[i] = spawnFallingFlake(false);
    }
  }
};

const calcLineDuration = (idx) => {
  const curr = props.lines?.[idx];
  const next = props.lines?.[idx + 1];
  if (curr && next && typeof curr.time === 'number' && typeof next.time === 'number') {
    const gapMs = (next.time - curr.time) * 1000;
    if (gapMs > 500) {
      return Math.max(700, Math.min(4500, gapMs * 0.72));
    }
  }
  return 2000;
};

const updateLyricLine = (newText, idx) => {
  if (snowState.value === 'melted') return;
  activeText = newText;
  lineWriteDuration = calcLineDuration(idx);

  if (snowState.value === 'burying') return;

  restoreCleanSnowGround();
  brushWidth = buildRoundCarvePaths(newText);
  lineStartTime = performance.now();
};

watch(
  [currentLyric, () => props.active],
  ([newText, newIdx]) => {
    if (newText === activeText && strokeSegments.length > 0) return;
    updateLyricLine(newText, newIdx);
  },
  { immediate: true },
);

watch(
  [() => props.time, () => props.trackDuration],
  ([time, duration]) => {
    if (typeof time !== 'number' || typeof duration !== 'number' || duration <= 0) return;
    const remaining = duration - time;
    if (remaining <= MELT_LEAD && remaining > 0) {
      if (snowState.value === 'ready' || snowState.value === 'burying') {
        meltStartTime = performance.now();
        snowState.value = 'melting';
      }
    } else if (snowState.value === 'melted' && remaining > MELT_LEAD + 2) {
      buryStartTime = 0;
      baseSnowSnapshot = null;
      snowState.value = 'burying';
      groundCtx?.clearRect(0, 0, width, height);
      activeText = currentLyric.value;
      lineWriteDuration = calcLineDuration(props.active);
    }
  },
);

const handleResize = () => {
  if (!containerRef.value) return;
  const nextWidth = containerRef.value.clientWidth;
  const nextHeight = containerRef.value.clientHeight;
  if (!nextWidth || !nextHeight) return;
  if (nextWidth === width && nextHeight === height) return;

  let tempOldCanvas = null;
  if (snowState.value === 'burying' && snowGroundCanvasRef.value && width > 0 && height > 0) {
    tempOldCanvas = document.createElement('canvas');
    tempOldCanvas.width = snowGroundCanvasRef.value.width;
    tempOldCanvas.height = snowGroundCanvasRef.value.height;
    tempOldCanvas.getContext('2d').drawImage(snowGroundCanvasRef.value, 0, 0);
  }

  initCanvas();

  if (snowState.value === 'melted') {
    groundCtx?.clearRect(0, 0, width, height);
    return;
  }

  if (snowState.value === 'burying') {
    if (tempOldCanvas && groundCtx && snowGroundCanvasRef.value) {
      groundCtx.save();
      groundCtx.setTransform(1, 0, 0, 1, 0, 0);
      groundCtx.drawImage(
        tempOldCanvas,
        0,
        0,
        snowGroundCanvasRef.value.width,
        snowGroundCanvasRef.value.height,
      );
      groundCtx.restore();
    }
    return;
  }

  if (snowState.value === 'ready') {
    restoreCleanSnowGround();
    captureBaseSnowSnapshot();
    if (activeText) {
      brushWidth = buildRoundCarvePaths(activeText);
      carveLyricStroke(performance.now());
    }
  }
};

// The loop pauses with the window and drops to 30fps while the scene is only the app
// backdrop; the snow drifts slowly enough that neither is noticeable.
const loop = useThemeLoop(animate, { isBackground: () => props.backgroundOnly });

onMounted(() => {
  createSnowflakeSprites();
  initCanvas();
  if (containerRef.value && 'ResizeObserver' in window) {
    resizeObserver = new ResizeObserver(() => handleResize());
    resizeObserver.observe(containerRef.value);
  }
  window.addEventListener('resize', handleResize);
  loop.start();
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  window.removeEventListener('resize', handleResize);
  loop.stop();
});
</script>
