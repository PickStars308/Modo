<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';

type CoverTile = { key: string | number; name: string; cover: string; subtitle: string };
type CanvasPosition = { x: number; y: number; distance: number };
const props = defineProps<{
  cards: CoverTile[]; topInset: number; repeat: boolean; tilt: number; paused?: boolean; initialPosition?: CanvasPosition;
  transitionTilt?: number; zoom?: number;
  activeIndex?: number;
  activeCell?: { row: number; column: number };
}>();
const emit = defineEmits<{ 'update:zoom': [zoom: number] }>();
const LATTICE_PITCH = 12;
const ZOOM_MIN = 0.55;
const ZOOM_MAX = 1.3;
const CULL_PAD = 24;
const zoomValue = ref(Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, props.zoom ?? 1)));
let targetZoom = zoomValue.value;
const count = computed(() => props.cards.length);
const surface = ref<HTMLElement>();
const viewport = ref({ width: 0, height: 0 });
const offset = ref({ x: props.initialPosition?.x ?? 0, y: props.initialPosition?.y ?? 0 });
const panning = ref(false);
const distance = ref(props.initialPosition?.distance ?? 0);
defineExpose({ position: (): CanvasPosition => ({ ...offset.value, distance: distance.value }) });
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
let pointer: { id: number; x: number; y: number; origin: typeof offset.value } | undefined;
let dragged = false;


watch(surface, (element, _, cleanup) => {
  if (!element) return;
  const measure = () => { viewport.value = { width: element.clientWidth, height: element.clientHeight }; };
  const observer = new ResizeObserver(measure);
  observer.observe(element);
  measure();
  cleanup(() => observer.disconnect());
}, { flush: 'post' });

const baseCardWidth = computed(() => {
  const { width, height } = viewport.value;
  const preferred = width <= 640 ? 128 : 180;
  return height ? Math.min(preferred, Math.max(104, height * 0.34)) : preferred;
});
const layout = computed(() => {
  const width = viewport.value.width;
  const compact = width <= 640;
  const gap = compact ? 5 : 7;
  const inset = compact ? 6 : 10;
  const cardWidth = Math.max(1, baseCardWidth.value);
  const columns = Math.max(1, Math.floor((width - 2 * inset + gap) / cardWidth));
  return {
    inset, columns, cardWidth,
    stepX: cardWidth + gap,
    stepY: cardWidth + gap,
  };
});

const origin = computed(() => ({ x: layout.value.inset + offset.value.x, y: props.topInset + offset.value.y }));
const planeScale = computed(() => zoomValue.value);
const cullScale = computed(() => Math.max(0.3, Math.floor(planeScale.value * 10) / 10));
const planeTransform = computed(() => {
  const { width, height } = viewport.value;
  const { x, y } = origin.value;
  const centreX = width / 2;
  const centreY = height / 2;
  return `translate3d(${centreX}px, ${centreY}px, 0) rotate(${props.tilt}deg) `
    + `scale(${planeScale.value}) translate3d(${x - centreX}px, ${y - centreY}px, 0)`;
});
const wrap = (value: number, length: number) => ((value % length) + length) % length;

type Tile = {
  key: string; index: number; y: number; w: number; h: number; tabbable: boolean; hero: boolean;
  from?: { dx: number; dy: number; sx: number; sy: number };
  slide?: { x: number; y: number };
};

const MOSAIC = [
  [0, 0, 3, 3], [3, 0, 2, 1], [3, 1, 2, 1], [3, 2, 2, 1], [0, 3, 2, 1], [2, 3, 1, 1], [3, 3, 1, 2], [0, 4, 2, 1], [2, 4, 1, 1], [4, 3, 1, 2],] as const;
const MOSAIC_SIZE = 5;
const MOSAIC_COVER = Array.from({ length: MOSAIC_SIZE * MOSAIC_SIZE }, () => ({ col: 0, row: 0, w: 1, h: 1 }));
for (const [col, row, w, h] of MOSAIC) {
  for (let dy = 0; dy < h; dy++) {
    for (let dx = 0; dx < w; dx++) {
      MOSAIC_COVER[(row + dy) * MOSAIC_SIZE + col + dx] = { col, row, w, h };
    }
  }
}
const HERO_CELLS = 3;

const coverOf = (row: number, column: number) =>
  MOSAIC_COVER[(((row % MOSAIC_SIZE) + MOSAIC_SIZE) % MOSAIC_SIZE) * MOSAIC_SIZE
  + (((column % MOSAIC_SIZE) + MOSAIC_SIZE) % MOSAIC_SIZE)];
const isAnchorCell = (row: number, column: number): boolean => {
  const cover = coverOf(row, column);
  return (((column % MOSAIC_SIZE) + MOSAIC_SIZE) % MOSAIC_SIZE) === cover.col
    && (((row % MOSAIC_SIZE) + MOSAIC_SIZE) % MOSAIC_SIZE) === cover.row;
};

const heroAnchor = ref<{ index: number; row: number; column: number } | null>(null);
let heroCorner = 0;
const visibleColumns = computed(() => {
  const { width, height } = viewport.value;
  const { stepX, stepY } = layout.value;
  const { x, y } = origin.value;
  const visible: Array<{ x: number; y: number; column: number; tiles: Tile[] }> = [];
  if (!count.value || !width || !height) return visible;
  if (!props.repeat) return [{ x: 0, y: 0, column: 0, tiles: [{ key: 'placeholder', index: 0, y: 0, w: layout.value.cardWidth, h: layout.value.cardWidth, tabbable: true, hero: false }] }];
  const radians = props.tilt * Math.PI / 180;
  const cosine = Math.cos(radians);
  const sine = Math.sin(radians);
  const angles = props.transitionTilt ? [radians, radians + props.transitionTilt * Math.PI / 180] : [radians];
  const scale = cullScale.value;
  const centreX = width / 2;
  const centreY = height / 2;
  const margin = CULL_PAD + Math.min(width, height) * 0.3;
  const corners = angles.flatMap(angle => {
    const cosineOf = Math.cos(angle);
    const sineOf = Math.sin(angle);
    return [[-margin, -margin], [width + margin, -margin],
    [-margin, height + margin], [width + margin, height + margin]].map(([left, top]) => {
      const screenX = (left - centreX) / scale;
      const screenY = (top - centreY) / scale;
      return {
        x: screenX * cosineOf + screenY * sineOf + centreX - x,
        y: -screenX * sineOf + screenY * cosineOf + centreY - y,
      };
    });
  });
  const firstColumn = Math.floor(Math.min(...corners.map(point => point.x)) / stepX);
  const lastColumn = Math.floor(Math.max(...corners.map(point => point.x)) / stepX);
  const topEdge = Math.min(...corners.map(point => point.y));
  const bottomEdge = Math.max(...corners.map(point => point.y));

  const heroAnchorValue = heroAnchor.value;
  const heroRow = heroAnchorValue && heroAnchorValue.index === props.activeIndex ? heroAnchorValue.row : Number.NaN;
  const heroColumn = heroAnchorValue && heroAnchorValue.index === props.activeIndex ? heroAnchorValue.column : Number.NaN;
  const cardWidth = layout.value.cardWidth;
  const gap = stepX - cardWidth;
  const heroSize = HERO_CELLS * cardWidth + (HERO_CELLS - 1) * gap;
  const hasHero = Number.isFinite(heroRow) && Number.isFinite(heroColumn);

  const heroGrowth = (row: number, column: number) => {
    const cover = coverOf(row, column);
    const split = cover.w === HERO_CELLS && cover.h === HERO_CELLS;
    const fromW = split ? cardWidth : cover.w * cardWidth + (cover.w - 1) * gap;
    const fromH = split ? cardWidth : cover.h * cardWidth + (cover.h - 1) * gap;
    let startColumn = 0;
    let startRow = 0;
    if (split) {
      startColumn = heroCorner % 2 ? HERO_CELLS - 1 : 0;
      startRow = heroCorner > 1 ? HERO_CELLS - 1 : 0;
    } else {
      const anchorColumn = column - wrap(column, MOSAIC_SIZE) + cover.col;
      const anchorRow = row - wrap(row, MOSAIC_SIZE) + cover.row;
      const clamp = (value: number, max: number) => Math.min(Math.max(value, 0), max);
      startColumn = clamp(anchorColumn - column, HERO_CELLS - cover.w);
      startRow = clamp(anchorRow - row, HERO_CELLS - cover.h);
    }
    return {
      dx: startColumn * stepX + fromW / 2 - heroSize / 2,
      dy: startRow * stepY + fromH / 2 - heroSize / 2,
      sx: fromW / heroSize,
      sy: fromH / heroSize,
    };
  };

  const seen = new Set<number>();
  const covered = new Set<string>();
  const markCovered = (row: number, column: number, w: number, h: number) => {
    for (let dy = 0; dy < h; dy += 1) {
      for (let dx = 0; dx < w; dx += 1) covered.add(`${row + dy}:${column + dx}`);
    }
  };
  const rowFirst = Math.floor(topEdge / stepY) - 2;
  const rowLast = Math.floor(bottomEdge / stepY);
  const heroNear = hasHero
    && heroColumn >= firstColumn - 8 && heroColumn <= lastColumn + 8
    && heroRow >= rowFirst - 8 && heroRow <= rowLast + 8;
  const flow = (row: number, column: number) => ({
    x: heroNear && row >= heroRow && row <= heroRow + HERO_CELLS - 1 && column > heroColumn ? HERO_CELLS - 1 : 0,
    y: heroNear && column >= heroColumn && column <= heroColumn + HERO_CELLS - 1 && row > heroRow ? HERO_CELLS - 1 : 0,
  });
  const renderFirst = heroNear && heroColumn < firstColumn - 1 ? heroColumn : firstColumn - 1;
  const renderLast = heroNear && heroColumn > lastColumn ? heroColumn : lastColumn;
  for (let column = renderFirst; column <= renderLast; column++) {
    const shift = 0;
    const firstRow = rowFirst;
    const lastRow = rowLast;
    const left = column * stepX;
    const tiles: Tile[] = [];
    let heroTile: Tile | undefined;
    const renderFirstRow = heroNear ? Math.min(firstRow, heroRow) : firstRow;
    const renderLastRow = heroNear ? Math.max(lastRow, heroRow) : lastRow;
    for (let row = renderFirstRow; row <= renderLastRow; row++) {
      if (heroNear && row === heroRow && column === heroColumn) {
        heroTile = {
          key: `hero:${row}:${column}:${props.activeIndex}`, index: props.activeIndex as number, y: row * stepY,
          w: heroSize, h: heroSize, tabbable: false, hero: true,
          from: heroGrowth(row, column),
        };
      }
      const inHeroBox = heroNear && row >= heroRow && row < heroRow + HERO_CELLS
        && column >= heroColumn && column < heroColumn + HERO_CELLS;
      const cover = coverOf(row, column);
      const splitSlot = cover.w === HERO_CELLS && cover.h === HERO_CELLS;
      const anchorColumn = column - wrap(column, MOSAIC_SIZE) + cover.col;
      const anchorRow = row - wrap(row, MOSAIC_SIZE) + cover.row;
      const straddles = heroNear
        && anchorColumn < heroColumn + HERO_CELLS && anchorColumn + cover.w > heroColumn
        && anchorRow < heroRow + HERO_CELLS && anchorRow + cover.h > heroRow;
      const still = inHeroBox ? { x: 0, y: 0 } : undefined;
      const flowHere = still ?? flow(row, column);
      const flowAnchor = still ?? flow(anchorRow, anchorColumn);
      const flowEnd = still ?? flow(anchorRow + cover.h - 1, anchorColumn + cover.w - 1);
      const uneven = heroNear && (flowAnchor.x !== flowEnd.x || flowAnchor.y !== flowEnd.y
        || flowHere.x !== flowAnchor.x || flowHere.y !== flowAnchor.y);
      const single = splitSlot || straddles || uneven;
      if (!single && !isAnchorCell(row, column)) continue;
      const tileWidth = single ? cardWidth : cover.w * cardWidth + (cover.w - 1) * gap;
      const tileHeight = single ? cardWidth : cover.h * cardWidth + (cover.h - 1) * gap;
      const sourceRow = row - flowHere.y;
      const sourceColumn = column - flowHere.x;
      const index = wrap(sourceRow * LATTICE_PITCH + sourceColumn + sourceRow, count.value);
      const top = row * stepY;
      const middleX = left + tileWidth / 2;
      const middleY = shift + top + tileHeight / 2;
      const screenX = centreX + scale * (x + middleX * cosine - middleY * sine - centreX);
      const screenY = centreY + scale * (y + middleX * sine + middleY * cosine - centreY);
      const tabbable = !inHeroBox && !seen.has(index) && screenX >= 0 && screenX < width && screenY >= 0 && screenY < height;
      if (tabbable) seen.add(index);
      const slide = flowHere.x || flowHere.y
        ? { x: -flowHere.x * stepX, y: -flowHere.y * stepY }
        : undefined;
      tiles.push({
        key: `${row}:${column}`,
        index, y: top, w: tileWidth, h: tileHeight, tabbable, hero: false, slide,
      });
      if (single) markCovered(row, column, 1, 1);
      else markCovered(anchorRow, anchorColumn, cover.w, cover.h);
    }
    if (heroTile) tiles.push(heroTile);
    if (heroNear) markCovered(heroRow, heroColumn, HERO_CELLS, HERO_CELLS);
    if (tiles.length) visible.push({ x: left, y: shift, column, tiles });
  }
  const groups = new Map(visible.map(group => [group.column, group]));
  const groupFor = (column: number) => {
    const existing = groups.get(column);
    if (existing) return existing;
    const created = { x: column * stepX, y: 0, column, tiles: [] as Tile[] };
    groups.set(column, created);
    visible.push(created);
    return created;
  };
  const fillFirstRow = Math.floor(topEdge / stepY) - 3;
  const fillLastRow = Math.floor(bottomEdge / stepY) + 1;
  for (let column = firstColumn; column <= lastColumn; column += 1) {
    for (let row = fillFirstRow; row <= fillLastRow; row += 1) {
      if (covered.has(`${row}:${column}`)) continue;
      groupFor(column).tiles.push({
        key: `fill:${row}:${column}`,
        index: wrap(row * LATTICE_PITCH + column + row, count.value),
        y: row * stepY, w: cardWidth, h: cardWidth, tabbable: false, hero: false,
      });
    }
  }
  visible.sort((a, b) => a.column - b.column);
  return visible;
});

const activeCellKey = () => (props.activeCell ? `${props.activeCell.row}:${props.activeCell.column}` : '');
watch([() => props.activeIndex, activeCellKey, layout, () => viewport.value], () => {
  const index = props.activeIndex;
  const { width, height, cardWidth, stepX, stepY, inset } = {
    width: viewport.value.width, height: viewport.value.height, ...layout.value,
  };
  if (index === undefined || index < 0 || !count.value || !width || !height) {
    heroAnchor.value = null;
    return;
  }
  const picked = props.activeCell;
  heroCorner = Math.floor(Math.random() * 4);
  if (picked) {
    heroAnchor.value = { index, row: picked.row, column: picked.column };
    return;
  }
  const gap = stepX - cardWidth;
  const heroSize = HERO_CELLS * cardWidth + (HERO_CELLS - 1) * gap;
  const anchorX = inset + offset.value.x;
  const anchorY = props.topInset + offset.value.y;
  const centrePlaneX = width / 2 - anchorX;
  const centrePlaneY = height / 2 - anchorY;
  const camera = zoomValue.value;
  const half = heroSize * camera / 2;
  const baseRow = Math.round(centrePlaneY / stepY);
  const baseColumn = Math.round(centrePlaneX / stepX);
  let best = Infinity;
  let row = Number.NaN;
  let column = Number.NaN;
  for (let rowOffset = -8; rowOffset <= 8; rowOffset++) {
    for (let columnOffset = -8; columnOffset <= 8; columnOffset++) {
      const candidateRow = baseRow + rowOffset;
      const candidateColumn = baseColumn + columnOffset;
      if (!isAnchorCell(candidateRow, candidateColumn)) continue;
      if (coverOf(candidateRow, candidateColumn).w !== HERO_CELLS) continue;
      const dx = candidateColumn * stepX + heroSize / 2 - centrePlaneX;
      const dy = candidateRow * stepY + heroSize / 2 - centrePlaneY;
      const screenX = width / 2 + camera * dx;
      const screenY = height / 2 + camera * dy;
      const fits = screenX - half >= 4 && screenX + half <= width - 4
        && screenY - half >= 4 && screenY + half <= height - 4;
      const score = (fits ? 0 : 1e12) + dx * dx + dy * dy;
      if (score >= best) continue;
      best = score;
      row = candidateRow;
      column = candidateColumn;
    }
  }
  heroAnchor.value = Number.isFinite(row) ? { index, row, column } : null;
}, { immediate: true });

let zoomFrame = 0;
let persistTimer: number | undefined;

function persistZoomNow(): void {
  window.clearTimeout(persistTimer);
  persistTimer = undefined;
  emit('update:zoom', Math.round(zoomValue.value * 1000) / 1000);
}

function settleZoom(): void {
  window.clearTimeout(persistTimer);
  persistTimer = window.setTimeout(persistZoomNow, 160);
}

function flushZoom(): void {
  if (persistTimer !== undefined) persistZoomNow();
}
window.addEventListener('pagehide', flushZoom);
onBeforeUnmount(() => {
  window.removeEventListener('pagehide', flushZoom);
  flushZoom();
});

function tickZoom(): void {
  const difference = targetZoom - zoomValue.value;
  if (Math.abs(difference) < 0.0008) {
    zoomValue.value = targetZoom;
    zoomFrame = 0;
    settleZoom();
    return;
  }
  zoomValue.value += difference * 0.3;
  zoomFrame = requestAnimationFrame(tickZoom);
}

function zoomTo(value: number): void {
  targetZoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value));
  if (reducedMotion.matches) {
    zoomValue.value = targetZoom;
    settleZoom();
    return;
  }
  if (!zoomFrame) zoomFrame = requestAnimationFrame(tickZoom);
}

function zoomWithWheel(event: WheelEvent): void {
  event.preventDefault();
  const delta = event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY;
  zoomTo(targetZoom * Math.exp(-delta * 0.0012));
}

watch(() => props.zoom, (value) => {
  if (typeof value !== 'number') return;
  if (Math.abs(value - targetZoom) < 0.0008) return;
  targetZoom = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value));
  zoomValue.value = targetZoom;
  if (zoomFrame) { cancelAnimationFrame(zoomFrame); zoomFrame = 0; }
});

onBeforeUnmount(() => {
  if (zoomFrame) cancelAnimationFrame(zoomFrame);
  window.clearTimeout(persistTimer);
});

const pinching = ref(false);
let pinch: { distance: number; zoom: number } | null = null;

function touchDistance(touches: TouchList): number {
  const [first, second] = [touches[0], touches[1]];
  return Math.hypot(second.clientX - first.clientX, second.clientY - first.clientY);
}

function pinchStart(event: TouchEvent): void {
  if (event.touches.length !== 2) return;
  pinching.value = true;
  pointer = undefined;
  panning.value = false;
  pinch = { distance: Math.max(1, touchDistance(event.touches)), zoom: targetZoom };
}

function pinchMove(event: TouchEvent): void {
  if (!pinching.value || event.touches.length < 2 || !pinch) return;
  event.preventDefault();
  zoomTo(pinch.zoom * (touchDistance(event.touches) / pinch.distance));
}

function pinchEnd(event: TouchEvent): void {
  if (event.touches.length >= 2) return;
  pinching.value = false;
  pinch = null;
}

function beginPan(event: PointerEvent): void {
  if (!event.isPrimary || event.button !== 0) return;
  dragged = false;
  if (props.repeat && count.value) {
    pointer = { id: event.pointerId, x: event.clientX, y: event.clientY, origin: offset.value };
  }
}

function movePan(event: PointerEvent): void {
  if (pinching.value) return;
  if (pointer?.id !== event.pointerId) return;
  const dx = event.clientX - pointer.x;
  const dy = event.clientY - pointer.y;
  if (!panning.value) {
    if (Math.hypot(dx, dy) < 6) return;
    dragged = true;
    panning.value = true;
    surface.value?.setPointerCapture(event.pointerId);
  }
  offset.value = { x: pointer.origin.x + dx, y: pointer.origin.y + dy };
}

function endPan(event: PointerEvent): void {
  if (pointer?.id !== event.pointerId) return;
  pointer = undefined;
  panning.value = false;
}

function leaveCanvas(event: PointerEvent): void {
  if (!panning.value) endPan(event);
}

function blockDraggedClick(event: MouseEvent): void {
  if (!dragged || event.detail === 0) return;
  event.stopPropagation();
  event.preventDefault();
}

function panWithKey(event: KeyboardEvent): void {
  if (!props.repeat || !count.value) return;
  const { x, y } = offset.value;
  const { stepX, stepY } = layout.value;
  switch (event.key) {
    case 'ArrowLeft': offset.value = { x: x + stepX, y }; break;
    case 'ArrowRight': offset.value = { x: x - stepX, y }; break;
    case 'ArrowUp': offset.value = { x, y: y + stepY }; break;
    case 'ArrowDown': offset.value = { x, y: y - stepY }; break;
    case 'Home': offset.value = { x: 0, y: 0 }; break;
    default: return;
  }
  event.preventDefault();
}
</script>

<template>
  <div ref="surface" class="cover-canvas" :class="{ 'can-pan': repeat && count, panning }" tabindex="0" role="group"
    aria-label="封面画布，可向四个方向拖动" @pointerdown="beginPan" @pointermove="movePan" @pointerup="endPan"
    @pointercancel="endPan" @pointerleave="leaveCanvas" @lostpointercapture.self="endPan" @wheel="zoomWithWheel"
    @touchstart.passive="pinchStart" @touchmove="pinchMove" @touchend.passive="pinchEnd" @touchcancel.passive="pinchEnd"
    @click.capture="blockDraggedClick" @dragstart.prevent @keydown.self="panWithKey">
    <div class="cover-plane" :style="{ transform: planeTransform }">
      <div ref="openLayer" class="cover-open">
        <div v-for="column in visibleColumns" :key="column.column" class="cover-column"
          :class="{ 'is-active-column': column.tiles.some(tile => tile.hero) }"
          :style="{ left: column.x + 'px', transform: `translate3d(0, ${column.y}px, 0)` }">
          <div v-for="tile in column.tiles" :key="tile.key" class="cover-tile"
            :class="{ 'is-hero': tile.hero, 'is-flowing': tile.slide }" :style="tile.from
              ? { top: tile.y + 'px', width: tile.w + 'px', height: tile.h + 'px', '--hero-dx': tile.from.dx + 'px', '--hero-dy': tile.from.dy + 'px', '--hero-sx': tile.from.sx, '--hero-sy': tile.from.sy }
              : tile.slide
                ? { top: tile.y + 'px', width: tile.w + 'px', height: tile.h + 'px', '--slide-x': tile.slide.x + 'px', '--slide-y': tile.slide.y + 'px' }
                : { top: tile.y + 'px', width: tile.w + 'px', height: tile.h + 'px' }">
            <slot :card="cards[tile.index]" :index="tile.index" :tabbable="tile.tabbable" :tile-key="tile.key"
              :hero="tile.hero" />
          </div>
        </div>
      </div>
    </div>
    <div v-if="!count" class="canvas-empty" :style="{ top: topInset + 'px' }">
      <slot name="empty" />
    </div>
  </div>
</template>

<style scoped>
.cover-canvas {
  position: absolute;
  inset: 0;
  overflow: clip;
  touch-action: none;
  user-select: none;
}

.cover-canvas.can-pan {
  cursor: grab;
}

.cover-canvas.panning,
.cover-canvas.panning :deep(*) {
  cursor: grabbing;
}

.cover-plane {
  position: absolute;
  top: 0;
  left: 0;
  transform-origin: 0 0;
  /* 缩放期间让浏览器把整片画布当成一个稳定的合成层：不这么做时每帧改 scale
     都会触发重新栅格化，弱 GPU 上就是一闪一闪的。 */
  will-change: transform;
  backface-visibility: hidden;
}

.cover-column,
.cover-tile {
  position: absolute;
  top: 0;
  left: 0;
}

.cover-column.is-active-column {
  z-index: 2;
}

/* 换歌时大砖是"长出来"的：从它顶掉的那块砖长到 3×3。
   横条只长高、竖条只长宽、小方格四边一起长，终点都是正方形。 */
.cover-tile.is-hero {
  z-index: 2;
  transform-origin: 50% 50%;
  animation: hero-grow 300ms cubic-bezier(.22, 1, .36, 1);
}

@keyframes hero-grow {

  /* 不再做透明度淡入：大砖底下垫着它顶掉的那几块旧砖，半透明会让旧砖的文字
     透出来变成双影。让它一开始就实心，只是尺寸从旧砖形状长到 3×3。 */
  from {
    transform: translate(var(--hero-dx, 0px), var(--hero-dy, 0px)) scale(var(--hero-sx, .34), var(--hero-sy, .34));
  }

  to {
    transform: translate(0, 0) scale(1, 1);
  }
}

@media (prefers-reduced-motion: reduce) {
  .cover-tile.is-hero {
    animation: none;
  }
}

/* 大砖撑开：被它顶掉的砖不是滑出去消失，而是被「挤到别的位置」——它们在格子里
   显示的是上游 2 格那张卡，动画就是从上游位置滑到本位（和大砖长大同一时长、同一条曲线）。
   格子位置不动、卡片尺寸不变，所以全程无缝：让出来的那 2 格正好被大砖吃掉。 */
.cover-tile.is-flowing {
  animation: cover-flow 300ms cubic-bezier(.22, 1, .36, 1) both;
}

@keyframes cover-flow {
  from {
    transform: translate(var(--slide-x, 0px), var(--slide-y, 0px));
  }

  to {
    transform: none;
  }
}

@media (prefers-reduced-motion: reduce) {
  .cover-tile.is-flowing {
    animation: none;
  }
}

.canvas-empty {
  position: absolute;
  inset-inline: 0;
}
</style>
