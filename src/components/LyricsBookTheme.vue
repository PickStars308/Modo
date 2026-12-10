<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = defineProps<{
  backgroundOnly?: boolean;
  lines: { time: number; text: string }[];
  active: number;
  cover?: string;
  title?: string;
  artist?: string;
  time?: number;
  playing?: boolean;
}>();
defineEmits<{ seek: [time: number] }>();

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(high, value));


const PAGE_SIZES = [4, 5, 3, 6];
const compact = ref(false);

interface Page { start: number; size: number }

const pages = computed<Page[]>(() => {
  const total = props.lines.length;
  const list: Page[] = [];
  let cursor = 0;
  let index = 0;
  while (cursor < total) {
    const size = Math.min(compact.value ? 3 : PAGE_SIZES[index % PAGE_SIZES.length], total - cursor);
    list.push({ start: cursor, size });
    cursor += size;
    index += 1;
  }
  return list;
});

const pageIndex = computed(() => {
  const found = pages.value.findIndex(page => props.active >= page.start && props.active < page.start + page.size);
  return found < 0 ? 0 : found;
});

const pageStart = computed(() => pages.value[pageIndex.value]?.start ?? 0);
const pageSize = computed(() => pages.value[pageIndex.value]?.size ?? 0);
const plateLeft = computed(() => true);
const folio = computed(() => pageIndex.value * 2 + 1);

const LAYOUTS: { kind: 'full' | 'float' }[] = [
  { kind: 'float' }, { kind: 'full' }, { kind: 'float' }, { kind: 'full' },
];
const layout = computed(() => LAYOUTS[pageIndex.value % LAYOUTS.length]);
const bigPlate = computed(() => layout.value.kind === 'full');

const corner = computed(() => {
  const left = pageIndex.value % 2 === 0;
  const bottom = Math.floor(pageIndex.value / 2) % 2 === 1;
  return `at-${bottom ? 'b' : 't'}${left ? 'l' : 'r'}`;
});

const bookTitle = computed(() => props.title || '无 题');
const closed = computed(() => props.backgroundOnly === true);
const focused = computed(() => props.backgroundOnly !== true && props.playing !== false);
const runningLeft = computed(() => bookTitle.value);
const runningRight = computed(() => `第 一 章 · ${bookTitle.value}`);

const currentText = computed(() => props.lines[props.active]?.text ?? '');

const progress = computed(() => {
  const line = props.lines[props.active];
  if (!line) return 0;
  const next = props.lines[props.active + 1];
  const span = Math.max(.4, (next?.time ?? line.time + 4) - line.time);
  return clamp(((props.time ?? line.time) - line.time) / span, 0, 1);
});

const currentChars = computed(() => Array.from(currentText.value));
const rawPos = computed(() => progress.value * currentChars.value.length);
const charFill = (index: number) => clamp(rawPos.value - index, 0, 1);
const charStyle = (index: number) => {
  const fill = charFill(index);
  if (fill <= 0) return {};
  return {
    backgroundColor: `rgba(214, 164, 86, ${(.72 * fill).toFixed(3)})`,
  };
};

const PROSE = [
  '院里的老槐树还在，春天一开花，风过处便落满整条青石台阶。',
  '祖母爱在檐下摆一张竹椅，手里摇着蒲扇，把整个下午摇得很慢。',
  '我常趴在门槛上数蚂蚁，数着数着就睡着了。',
  '醒来时灶间的香气早已漫进堂屋，混着柴火与米汤的味道。',
  '后来我们搬进城里，那口大水缸、那扇木门都留在了原处。',
  '门框上一年高过一道的刻痕，也再没有谁去添上新的。',
  '偶尔回去推开吱呀作响的门，浮尘便一齐扬起来。',
  '它们在斜光里慢慢地打着旋儿，像一群不肯散去的人。',
  '檐角的铜铃被风吹响，声音短而清，像一声叹息。',
  '天色暗下来时，远山的轮廓就淡成一道灰线。',
  '窗外的光一寸寸挪过地面，把屋里照得透亮。',
  '风从门缝里钻进来，带着院子里青草的气味。',
  '谁也没有说话，只听见远处传来几声犬吠。',
  '那些旧事像被翻过的纸页，一页压着一页。',
  '茶凉了又续，续了又凉，灯芯轻轻爆了一下。',
  '夜里落过一场雨，清早的石阶上还留着水痕。',
];

interface FlowLine { text: string; time: number; chars: string[]; current: boolean }
type FlowItem = { kind: 'text'; text: string } | { kind: 'line'; line: FlowLine };

function lineFlow(offsets: number[], seed: number, total: number): FlowItem[] {
  const items: FlowItem[] = [];
  const cadence = compact.value ? 1 : 2;
  const zone = Math.min(total, offsets.length * cadence);
  let li = 0;
  for (let i = 0; i < total; i += 1) {
    items.push({ kind: 'text', text: PROSE[(seed + i) % PROSE.length] });
    if (i + 1 <= zone && (i + 1) % cadence === 0 && li < offsets.length) {
      const off = offsets[li];
      const line = props.lines[pageStart.value + off];
      if (line) {
        items.push({
          kind: 'line',
          line: {
            text: line.text,
            time: line.time,
            chars: Array.from(line.text),
            current: pageStart.value + off === props.active,
          },
        });
      }
      li += 1;
    }
  }
  while (li < offsets.length) {
    const off = offsets[li];
    const line = props.lines[pageStart.value + off];
    if (line) {
      items.push({
        kind: 'line',
        line: {
          text: line.text,
          time: line.time,
          chars: Array.from(line.text),
          current: pageStart.value + off === props.active,
        },
      });
    }
    li += 1;
  }
  return items;
}

const leftOffsets = computed(() => {
  const out: number[] = [];
  for (let i = 0; i < pageSize.value; i += 1) {
    if (!bigPlate.value && i % 2 === 0) out.push(i);
  }
  return out;
});
const rightOffsets = computed(() => {
  const out: number[] = [];
  for (let i = 0; i < pageSize.value; i += 1) {
    if (bigPlate.value || i % 2 === 1) out.push(i);
  }
  return out;
});

const leftFlow = computed(() => lineFlow(leftOffsets.value, pageIndex.value * 5, 13));
const rightFlow = computed(() => lineFlow(rightOffsets.value, pageIndex.value * 5 + 3, 15));
function chunk(items: FlowItem[]): FlowItem[][] {
  const out: FlowItem[][] = [];
  for (let i = 0; i < items.length; i += 6) out.push(items.slice(i, i + 6));
  return out;
}
const leftFlowChunks = computed(() => chunk(leftFlow.value));
const rightFlowChunks = computed(() => chunk(rightFlow.value));

const plateProse = computed(() => {
  const seed = pageIndex.value * 7;
  const paras: string[] = [];
  let buf = '';
  for (let i = 0; i < 18; i += 1) {
    buf += PROSE[(seed + i) % PROSE.length];
    if ((i + 1) % 6 === 0) { paras.push(buf); buf = ''; }
  }
  if (buf) paras.push(buf);
  return paras;
});

const bookRef = ref<HTMLElement>();
const ROTATE_X = 11;
const ROTATE_Y = -6;
const focusScale = ref(2.4);

let targetX = 0;
let targetY = 0;
let curX = 0;
let curY = 0;
let rafId = 0;
let lastIndex = -1;

function updateViewport(): void {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const area = Math.min(vw / 1280, vh / 800);
  const small = window.matchMedia('(max-width: 600px), (max-height: 520px)').matches;
  compact.value = small;
  const base = small ? 1.15 + area * 0.45 : 1.35 + area * 1.25;
  focusScale.value = small ? clamp(base, 1.15, 1.6) : clamp(base, 1.35, 3.2);
}


function onResize(): void {
  updateViewport();
  applyCamera();
  lastIndex = -1;
  if (focused.value) scheduleCamera();
  void updateTarget(true);
}

function applyCamera(): void {
  const book = bookRef.value;
  if (!book) return;
  const scale = focused.value ? focusScale.value : 1;
  const tilt = focused.value ? '' : `rotateX(${ROTATE_X}deg) rotateY(${ROTATE_Y}deg) `;
  book.style.transform = `${tilt}translate3d(${curX.toFixed(2)}px, ${curY.toFixed(2)}px, 0) scale(${scale.toFixed(3)})`;
}

function cameraTick(): void {
  const dx = targetX - curX;
  const dy = targetY - curY;
  if (Math.abs(dx) > .08 || Math.abs(dy) > .08) {
    curX += dx * .18;
    curY += dy * .18;
    applyCamera();
    rafId = requestAnimationFrame(cameraTick);
  } else {
    if (Math.abs(dx) > 0 || Math.abs(dy) > 0) {
      curX = targetX;
      curY = targetY;
      applyCamera();
    }
    rafId = 0;
  }
}

function scheduleCamera(): void {
  if (!rafId) rafId = requestAnimationFrame(cameraTick);
}

function localCenter(el: HTMLElement, root: HTMLElement): { x: number; y: number } {
  let x = 0;
  let y = 0;
  let node: HTMLElement | null = el;
  while (node && node !== root) {
    x += node.offsetLeft;
    y += node.offsetTop;
    const parent = node.offsetParent as HTMLElement | null;
    if (!parent || parent === node) break;
    node = parent;
  }
  return { x: x + el.offsetWidth / 2, y: y + el.offsetHeight / 2 };
}

function resetCamera(): void {
  targetX = 0;
  targetY = 0;
  lastIndex = -1;
}

async function updateTarget(force = false): Promise<void> {
  if (!focused.value) { resetCamera(); return; }
  await nextTick();
  const book = bookRef.value;
  const lineEl = book?.querySelector<HTMLElement>('.lyric-inline.current');
  const body = lineEl?.closest<HTMLElement>('.page-body');
  if (!book || !body || !lineEl || !body.clientHeight) { resetCamera(); return; }
  const chars = lineEl.querySelectorAll<HTMLElement>('.ink-char');
  if (!chars.length) { resetCamera(); return; }
  const index = Math.min(chars.length - 1, Math.max(0, Math.floor(rawPos.value)));
  if (!force && index === lastIndex) return;
  lastIndex = index;
  const char = chars[index];
  const { x, y } = localCenter(char, book);
  const bodyTop = localCenter(body, book).y - body.offsetHeight / 2;
  const lineTop = localCenter(chars[0], book).y - chars[0].offsetHeight / 2 - bodyTop;
  const lastChar = chars[chars.length - 1];
  const lineBottom = localCenter(lastChar, book).y + lastChar.offsetHeight / 2 - bodyTop;
  const wholeLineFits = lineBottom - lineTop <= body.clientHeight;
  const top = wholeLineFits ? lineTop : y - char.offsetHeight / 2 - bodyTop;
  const bottom = wholeLineFits ? lineBottom : y + char.offsetHeight / 2 - bodyTop;
  // Reveal the line, or the active row of a line taller than the page.
  body.scrollTop = clamp(body.scrollTop, Math.ceil(bottom - body.clientHeight), Math.floor(top));
  const visibleY = y - body.scrollTop;
  const scale = focusScale.value;
  targetX = -(x - book.offsetWidth / 2) * scale;
  targetY = -(visibleY - book.offsetHeight / 2) * scale;
}

watch(() => props.active, () => { scheduleCamera(); void updateTarget(true); });
watch(() => props.time, () => { if (focused.value) scheduleCamera(); void updateTarget(); });
watch(focused, (active) => {
  applyCamera();
  if (active) { scheduleCamera(); void updateTarget(true); }
  else resetCamera();
});
watch([pageIndex, pageStart, compact], () => {
  bookRef.value?.querySelectorAll<HTMLElement>('.flow').forEach(body => { body.scrollTop = 0; });
  resetCamera();
  void updateTarget(true);
});

onMounted(() => {
  updateViewport();
  window.addEventListener('resize', onResize);
  window.visualViewport?.addEventListener('resize', onResize);
  applyCamera();
  void updateTarget(true);
});

onBeforeUnmount(() => {
  if (rafId) cancelAnimationFrame(rafId);
  window.removeEventListener('resize', onResize);
  window.visualViewport?.removeEventListener('resize', onResize);
});
</script>

<template>
  <div class="book-theme theme-background-surface" :class="{ 'is-quiet': backgroundOnly, compact }">
    <div class="stage">
      <div ref="bookRef" class="book" :class="{ 'is-closed': closed }">
        <div class="spread">
          <article class="page" :class="plateLeft ? 'page--left' : 'page--right'">
            <header class="running">
              <span class="running-text">{{ plateLeft ? runningLeft : runningRight }}</span>
            </header>

            <div v-if="bigPlate" class="page-body plate-full">
              <img v-if="cover" :src="cover" alt="" draggable="false" class="plate-full-img" />
              <span v-else class="plate-empty" aria-hidden="true">◍</span>
              <p class="plate-caption">{{ bookTitle }}<span v-if="artist"> · {{ artist }}</span></p>
            </div>
            <div v-else class="page-body flow">
              <p v-if="!compact" class="para">{{ plateProse[0] }}</p>
              <img v-if="cover" :src="cover" alt="" draggable="false" class="plate-float" :class="corner"
                @load="updateTarget(true)" />
              <p v-for="(para, pi) in leftFlowChunks" :key="pi" class="para">
                <template v-for="(item, i) in para" :key="i">
                  <template v-if="item.kind === 'text'">{{ item.text }}</template>
                  <span v-else-if="!item.line.current" class="lyric-inline" role="button" tabindex="0" :data-lyric-seek="item.line.time">{{ item.line.text }}</span>
                  <span v-else :key="active" class="lyric-inline current lyric-glow-line" role="button" tabindex="0" :data-lyric-seek="item.line.time">
                    <span v-for="(ch, ci) in item.line.chars" :key="ci" class="ink-char lyric-glow-glyph" :style="{ ...charStyle(ci), '--lyric-glow-delay': Math.min(ci * 55, 2400) + 'ms' }">{{ ch
                      }}</span>
                  </span>
                </template>
              </p>
            </div>

            <footer class="folio-row">
              <span class="orn" aria-hidden="true">❧</span>
              <span class="folio">{{ folio }}</span>
              <span class="orn" aria-hidden="true">❧</span>
            </footer>
          </article>

          <article class="page" :class="plateLeft ? 'page--right' : 'page--left'">
            <header class="running">
              <span class="running-text">{{ plateLeft ? runningRight : runningLeft }}</span>
            </header>

            <div class="page-body flow">
              <p class="chapter">第 一 章</p>
              <h2 class="headline">{{ bookTitle }}</h2>
              <div class="rule"></div>
              <p v-for="(para, pi) in rightFlowChunks" :key="pi" class="para">
                <template v-for="(item, i) in para" :key="i">
                  <template v-if="item.kind === 'text'">{{ item.text }}</template>
                  <span v-else-if="!item.line.current" class="lyric-inline" role="button" tabindex="0" :data-lyric-seek="item.line.time">{{ item.line.text }}</span>
                  <span v-else :key="active" class="lyric-inline current lyric-glow-line" role="button" tabindex="0" :data-lyric-seek="item.line.time">
                    <span v-for="(ch, ci) in item.line.chars" :key="ci" class="ink-char lyric-glow-glyph" :style="{ ...charStyle(ci), '--lyric-glow-delay': Math.min(ci * 55, 2400) + 'ms' }">{{ ch
                      }}</span>
                  </span>
                </template>
              </p>
            </div>

            <footer class="folio-row">
              <span class="orn" aria-hidden="true">❧</span>
              <span class="folio">{{ folio + 1 }}</span>
              <span class="orn" aria-hidden="true">❧</span>
            </footer>
          </article>
        </div>

        <Transition name="cover">
          <div v-if="closed" class="cover-plate">
            <div class="cover-frame"></div>
            <p class="cover-title">{{ bookTitle }}</p>
            <img v-if="cover" :src="cover" alt="" draggable="false" class="cover-img" />
            <p class="cover-artist">{{ artist || '—' }}</p>
          </div>
        </Transition>
      </div>
    </div>
  </div>
</template>

<style scoped>
.book-theme {
  -webkit-font-smoothing: antialiased;
  text-rendering: optimizeLegibility;
  position: relative;
  width: 100%;
  height: 100%;
  overflow: hidden;
  color: #2a2018;
  font-family: Georgia, "Times New Roman", "Songti SC", "STSong", "SimSun", serif;
  background: radial-gradient(circle at 46% 28%, #4b3f2e 0%, #241e16 54%, #0a0806 100%);
}

.stage {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  perspective: 2400px;
  perspective-origin: 50% 46%;
}

.book {
  position: relative;
  width: auto;
  height: min(76vh, 620px);
  aspect-ratio: 1.5 / 1;
  max-width: 82vw;
  transform: rotateX(11deg) rotateY(-6deg);
  transform-style: preserve-3d;
}
.spread {
  position: absolute;
  inset: 0;
  display: grid;
  grid-template-columns: 1fr 1fr;
  overflow: hidden;
  border-radius: 5px;
  perspective: 1600px;
  perspective-origin: 50% 50%;
  background: #f2e8d5;
  transition: opacity 240ms ease;
  box-shadow: 0 44px 84px -34px rgba(0, 0, 0, .9), 0 0 0 1px rgba(0, 0, 0, .38);
}

.book.is-closed .spread {
  opacity: 0;
  transition-delay: 400ms;
}

.page {
  position: relative;
  display: flex;
  flex-direction: column;
  min-width: 0;
  padding-block: 3.1% 2.2%;
  overflow: hidden;
  background:
    radial-gradient(circle at 76% 10%, rgba(255, 255, 255, .55), transparent 62%),
    linear-gradient(90deg, rgba(0, 0, 0, .05), transparent 20%, transparent 80%, rgba(0, 0, 0, .07)),
    #f2e8d5;
}

.page--left {
  left: 0;
  padding-left: 8.6%;
  padding-right: 4.4%;
  box-shadow: inset -20px 0 28px -24px rgba(0, 0, 0, .9);
}

.page--right {
  right: 0;
  padding-left: 4.4%;
  padding-right: 8.6%;
  box-shadow: inset 20px 0 28px -24px rgba(0, 0, 0, .9);
}

.running {
  display: flex;
  align-items: center;
  gap: .8em;
  flex: none;
  margin-bottom: .7em;
  color: #94805f;
  font-size: clamp(7px, .95vh, 10px);
  letter-spacing: .26em;
}

.running::after {
  content: '';
  flex: 1 1 auto;
  height: 1px;
  background: linear-gradient(90deg, rgba(120, 90, 50, .45), rgba(120, 90, 50, 0));
}

.page--right .running {
  flex-direction: row-reverse;
}

.page--right .running::after {
  background: linear-gradient(270deg, rgba(120, 90, 50, .45), rgba(120, 90, 50, 0));
}

.running-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.page-body {
  display: block;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
}

.flow {
  font-size: clamp(9px, 1.16vh, 13px);
  line-height: 1.78;
  text-align: justify;
  overflow-wrap: anywhere;
}

.para {
  margin: 0 0 .5em;
  text-indent: 2em;
  color: #4a3a2a;
}

.lyric-inline {
  color: #6d4029;
  font-weight: 600;
}

.lyric-inline.current {
  color: #38200f;
}

.ink-char {
  position: relative;
  border-radius: 3px;
  transition: background-color 240ms ease, color 240ms ease;
}

.chapter {
  margin: 0 0 .18em;
  font-size: clamp(7px, .95vh, 10px);
  letter-spacing: .5em;
  color: #8d765a;
  text-indent: 0;
}

.headline {
  margin: 0 0 .34em;
  font-size: clamp(13px, 1.95vh, 22px);
  font-weight: 600;
  letter-spacing: .28em;
  color: #3a2a1b;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
}

.rule {
  height: 1px;
  margin-bottom: .62em;
  background: linear-gradient(90deg, rgba(120, 90, 50, .55), rgba(120, 90, 50, 0));
}

.plate-float {
  width: 44%;
  margin: .25em 1em .6em .2em;
  float: left;
  border-radius: 2px;
  object-fit: cover;
  filter: sepia(.2) contrast(.97) saturate(.9);
  box-shadow: 0 10px 22px -16px rgba(0, 0, 0, .8), 0 0 0 1px rgba(120, 90, 50, .28);
}

.plate-float.at-tl {
  float: left;
  margin: .25em 1em .6em .2em;
}

.plate-float.at-tr {
  float: right;
  margin: .25em .2em .6em 1em;
}

.plate-float.at-bl {
  float: left;
  margin: 2em 1em .6em .2em;
}

.plate-float.at-br {
  float: right;
  margin: 2em .2em .6em 1em;
}

.plate-full {
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: .7em;
  min-height: 0;
}

.plate-full-img {
  display: block;
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  filter: sepia(.2) contrast(.97) saturate(.9);
  box-shadow: 0 16px 30px -20px rgba(0, 0, 0, .85), 0 0 0 1px rgba(120, 90, 50, .3);
}

.plate-empty {
  font-size: 1.8rem;
  color: #bda98c;
}

.plate-caption {
  margin: 0;
  font-size: clamp(8px, 1vh, 11px);
  letter-spacing: .16em;
  color: #6c5843;
  text-align: center;
}

.folio-row {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: .8em;
  flex: none;
  margin-top: .5em;
  color: #93805f;
  font-size: clamp(7px, .95vh, 10px);
  letter-spacing: .2em;
}

.orn {
  font-size: .9em;
  color: #b08a52;
  opacity: .7;
}

.folio {
  font-variant-numeric: tabular-nums;
}

.cover-plate {
  position: absolute;
  top: 0;
  left: 25%;
  width: 50%;
  height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 1.1em;
  padding: 8%;
  border-radius: 6px;
  transform-origin: left center;
  backface-visibility: hidden;
  background:
    radial-gradient(circle at 26% 14%, rgba(255, 214, 150, .18), transparent 52%),
    radial-gradient(circle at 82% 92%, rgba(0, 0, 0, .45), transparent 58%),
    repeating-linear-gradient(48deg, rgba(0, 0, 0, .05) 0 2px, rgba(255, 255, 255, .022) 2px 4px),
    linear-gradient(152deg, #7d4726 0%, #5b3019 46%, #3a1a0d 100%);
  box-shadow:
    inset 0 0 0 1px rgba(255, 220, 170, .12),
    inset -18px 0 30px -20px rgba(0, 0, 0, .95),
    inset 18px 0 30px -20px rgba(0, 0, 0, .9),
    0 30px 60px -28px rgba(0, 0, 0, .9);
  z-index: 5;
}

.cover-frame {
  position: absolute;
  inset: 5%;
  border: 1px solid rgba(226, 190, 130, .34);
  border-radius: 3px;
  pointer-events: none;
}

.cover-title {
  margin: 0;
  font-size: clamp(14px, 2.1vh, 24px);
  letter-spacing: .42em;
  color: #f3dfb8;
  text-shadow: 0 1px 0 rgba(0, 0, 0, .5);
}

.cover-img {
  width: min(46%, 220px);
  aspect-ratio: 1;
  object-fit: cover;
  border: 3px solid rgba(243, 223, 184, .5);
  box-shadow: 0 10px 24px -14px rgba(0, 0, 0, .9);
  filter: sepia(.25) saturate(.85) brightness(.92);
}

.cover-artist {
  margin: 0;
  font-size: clamp(8px, 1.1vh, 12px);
  letter-spacing: .3em;
  color: rgba(243, 223, 184, .72);
}

.cover-enter-active,
.cover-leave-active {
  transition: transform 640ms cubic-bezier(.42, .02, .16, 1), opacity 640ms ease;
}

.cover-enter-from,
.cover-leave-to {
  transform: rotateY(-176deg);
  opacity: 0;
}

.is-quiet .ink-char {
  background: transparent !important;
  color: inherit;
}

@media (prefers-reduced-motion: reduce) {
  .book {
    transition: none;
  }

  .ink-char {
    transition: none;
  }
}
.compact .book {
  height: min(84vh, 620px);
  height: min(84dvh, 620px);
  max-width: 92vw;
}
.compact .flow {
  font-size: clamp(8px, 2.3vw, 12px);
  line-height: 1.55;
}
.compact .para {
  margin-bottom: .35em;
}
.compact .headline {
  font-size: clamp(10px, 1.35vh, 15px);
}
@media (max-height: 520px) {
  .compact .flow {
    font-size: clamp(8px, 2.2vh, 12px);
  }
}
</style>
