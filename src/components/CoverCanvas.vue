<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue';

type CoverTile = { key: string | number; name: string; cover: string; subtitle: string };
type CanvasPosition = { x: number; y: number; distance: number };
const props = defineProps<{
  cards: CoverTile[]; topInset: number; repeat: boolean; tilt: number; paused?: boolean; initialPosition?: CanvasPosition;
  transitionTilt?: number; zoom?: number;
}>();
const emit = defineEmits<{ 'update:zoom': [zoom: number] }>();
const LATTICE_PITCH = 12;
const ZOOM_MIN = 0.35;
const ZOOM_MAX = 1.3;
// Declared before `layout` because the layout getter reads it, and the watcher
// below evaluates the layout as soon as it is registered.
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

watch(() => props.tilt && props.repeat && count.value && !props.paused, (animate, _, cleanup) => {
  if (!animate) return;
  let frame = 0;
  let previous: number | undefined;
  function advance(now: number): void {
    if (previous !== undefined && !document.hidden) distance.value += Math.min(40, now - previous) * .021;
    previous = now;
    frame = requestAnimationFrame(advance);
  }
  function syncMotion(): void {
    cancelAnimationFrame(frame);
    previous = undefined;
    if (!reducedMotion.matches) frame = requestAnimationFrame(advance);
  }
  reducedMotion.addEventListener('change', syncMotion);
  syncMotion();
  cleanup(() => {
    reducedMotion.removeEventListener('change', syncMotion);
    cancelAnimationFrame(frame);
  });
}, { immediate: true });

watch(surface, (element, _, cleanup) => {
  if (!element) return;
  const measure = () => { viewport.value = { width: element.clientWidth, height: element.clientHeight }; };
  const observer = new ResizeObserver(measure);
  observer.observe(element);
  measure();
  cleanup(() => observer.disconnect());
}, { flush: 'post' });

const layout = computed(() => {
  const width = viewport.value.width;
  const height = viewport.value.height;
  const compact = width <= 640;
  const gap = compact ? 10 : 16;
  const inset = compact ? 16 : 24;
  // The grid used to size purely from width, which made cards nearly half the
  // screen tall on landscape phones (short viewports). Cap the preferred size by
  // height so short screens get more, smaller tiles; desktop sizing is unchanged.
  const preferred = compact ? 112 : 166;
  // Zoom scales the tile size: bigger tiles mean fewer columns, i.e. a closer view.
  const zoom = zoomValue.value;
  const target = (height ? Math.min(preferred, Math.max(72, height * 0.3)) : preferred) * zoom;
  // The tile size stays continuous while zooming. Stretching it to fill the row
  // (the old behaviour) quantised the layout to whole column counts, which made
  // the zoom jump between discrete sizes instead of gliding.
  const columns = Math.max(1, Math.floor((width - 2 * inset + gap) / target));
  const cardWidth = Math.max(1, target);
  return {
    inset, columns, cardWidth,
    stepX: cardWidth + gap,
    stepY: cardWidth + gap,
  };
});
// Zooming keeps whatever sits at the centre of the viewport in place: the grid is
// re-anchored by the ratio the step size changed, instead of growing from the
// top-left corner.
watch(layout, (next, previous) => {
  if (!previous || !next.stepX || !previous.stepX) return;
  if (!count.value || !props.repeat) return;
  const { width, height } = viewport.value;
  if (!width || !height) return;
  const ratioX = next.stepX / previous.stepX;
  const ratioY = next.stepY / previous.stepY;
  const centreX = width / 2 - next.inset;
  const centreY = height / 2 - props.topInset;
  offset.value = {
    x: centreX * (1 - ratioX) + offset.value.x * ratioX,
    y: centreY * (1 - ratioY) + offset.value.y * ratioY,
  };
});

const origin = computed(() => ({ x: layout.value.inset + offset.value.x, y: props.topInset + offset.value.y }));
const planeStyle = computed(() => ({
  transform: `translate3d(${origin.value.x}px, ${origin.value.y}px, 0) rotate(${props.tilt}deg)`,
}));
const wrap = (value: number, length: number) => ((value % length) + length) % length;

type Tile = { key: string; index: number; y: number; tabbable: boolean };
const visibleColumns = computed(() => {
  const { width, height } = viewport.value;
  const { stepX, stepY } = layout.value;
  const { x, y } = origin.value;
  const visible: Array<{ x: number; y: number; column: number; tiles: Tile[] }> = [];
  if (!count.value || !width || !height) return visible;
  if (!props.repeat) return [{ x: 0, y: 0, column: 0, tiles: [{ key: 'placeholder', index: 0, y: 0, tabbable: true }] }];
  const radians = props.tilt * Math.PI / 180;
  const cosine = Math.cos(radians);
  const sine = Math.sin(radians);
  // Project the viewport into the rotated grid so diagonal drags never expose an unloaded edge.
  const angles = props.transitionTilt ? [radians, radians + props.transitionTilt * Math.PI / 180] : [radians];
  const corners = angles.flatMap(angle => [[0, 0], [width, 0], [0, height], [width, height]].map(([left, top]) => ({
    x: (left - x) * Math.cos(angle) + (top - y) * Math.sin(angle),
    y: -(left - x) * Math.sin(angle) + (top - y) * Math.cos(angle),
  })));
  const firstColumn = Math.floor(Math.min(...corners.map(point => point.x)) / stepX);
  const lastColumn = Math.floor(Math.max(...corners.map(point => point.x)) / stepX);
  const topEdge = Math.min(...corners.map(point => point.y));
  const bottomEdge = Math.max(...corners.map(point => point.y));
  const seen = new Set<number>();
  for (let column = firstColumn; column <= lastColumn; column++) {
    const odd = wrap(column, 2) === 1;
    const shift = props.tilt ? (odd ? stepY / 2 + distance.value : -distance.value) : 0;
    const firstRow = Math.floor((topEdge - shift) / stepY);
    const lastRow = Math.floor((bottomEdge - shift) / stepY);
    const left = column * stepX;
    const tiles: Tile[] = [];
    for (let row = firstRow; row <= lastRow; row++) {
      // Placement uses a fixed lattice, not the current column count: otherwise
      // changing the zoom (which changes `columns`) would reshuffle every album
      // instead of scaling the wall around the viewport centre. The row shift
      // keeps neighbouring rows from repeating the same album.
      const index = wrap(row * LATTICE_PITCH + column + row, count.value);
      const top = row * stepY;
      const middleX = left + layout.value.cardWidth / 2;
      const middleY = shift + top + layout.value.cardWidth / 2;
      const screenX = x + middleX * cosine - middleY * sine;
      const screenY = y + middleX * sine + middleY * cosine;
      const tabbable = !seen.has(index) && screenX >= 0 && screenX < width && screenY >= 0 && screenY < height;
      if (tabbable) seen.add(index);
      tiles.push({ key: `${row}:${column}:${index}`, index, y: top, tabbable });
    }
    visible.push({ x: left, y: shift, column, tiles });
  }
  return visible;
});

// The wall eases toward the requested zoom, so the wheel and the pinch both read
// as continuous motion instead of jumping between discrete sizes.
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

// Closing the window mid-animation must not lose the zoom: flush it on the way out.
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

// Desktop: exponential wheel response — one notch is a smooth step, a trackpad
// glide keeps zooming for as long as the fingers move.
function zoomWithWheel(event: WheelEvent): void {
  event.preventDefault();
  const delta = event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY;
  zoomTo(targetZoom * Math.exp(-delta * 0.0012));
}

// Adopt external zoom changes (e.g. a persisted value arriving late).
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

// Touch: two fingers pinch to zoom; a single finger still pans.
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
  <div ref="surface" class="cover-canvas" :class="{ 'can-pan': repeat && count, panning }" tabindex="0"
    role="group" aria-label="封面画布，可向四个方向拖动"
    @pointerdown="beginPan" @pointermove="movePan" @pointerup="endPan" @pointercancel="endPan"
    @pointerleave="leaveCanvas" @lostpointercapture.self="endPan"
    @wheel="zoomWithWheel" @touchstart.passive="pinchStart" @touchmove="pinchMove" @touchend.passive="pinchEnd"
    @touchcancel.passive="pinchEnd"
    @click.capture="blockDraggedClick" @dragstart.prevent @keydown.self="panWithKey">
    <div class="cover-plane" :style="planeStyle">
      <div v-for="column in visibleColumns" :key="column.column" class="cover-column"
        :style="{ left: column.x + 'px', transform: `translate3d(0, ${column.y}px, 0)` }">
        <div v-for="tile in column.tiles" :key="tile.key" class="cover-tile"
          :style="{ top: tile.y + 'px', width: layout.cardWidth + 'px' }">
          <slot :card="cards[tile.index]" :index="tile.index" :tabbable="tile.tabbable" :tile-key="tile.key" />
        </div>
      </div>
    </div>
    <div v-if="!count" class="canvas-empty" :style="{ top: topInset + 'px' }"><slot name="empty" /></div>
  </div>
</template>

<style scoped>
.cover-canvas { position: absolute; inset: 0; overflow: clip; touch-action: none; user-select: none; }
.cover-canvas.can-pan { cursor: grab; }
.cover-canvas.panning, .cover-canvas.panning :deep(*) { cursor: grabbing; }
.cover-plane { position: absolute; top: 0; left: 0; transform-origin: 0 0; }
.cover-column, .cover-tile { position: absolute; top: 0; left: 0; }
.canvas-empty { position: absolute; inset-inline: 0; }
</style>
