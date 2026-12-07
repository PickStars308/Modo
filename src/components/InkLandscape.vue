<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = defineProps<{ preview?: boolean; cue?: string }>();
const canvas = ref<HTMLCanvasElement | null>(null);
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let observer: ResizeObserver | undefined;
let frame = 0;
let nextDrop = 0;
let accentStart = -Infinity;
let accentDirection = 1;
let accentPhase = 0;
watch(() => props.cue, cue => {
  accentStart = cue === undefined ? -Infinity : performance.now() / 1000;
  accentDirection *= -1;
  accentPhase = Math.random() * Math.PI * 2;
}, { immediate: true });
const drops: { x: number; y: number; start: number; volume: number }[] = [];
const lifetime = (volume: number) => 3.4 + Math.sqrt(volume) * .95;

function mistStamp() {
  const stamp = document.createElement('canvas');
  stamp.width = stamp.height = 112;
  const c = stamp.getContext('2d')!;
  for (let i = 0; i < 48; i++) {
    const angle = Math.random() * Math.PI * 2;
    const offset = Math.random() ** .8 * 29;
    const x = 56 + Math.cos(angle) * offset, y = 56 + Math.sin(angle) * offset;
    const radius = 9 + Math.random() * 17;
    const pigment = c.createRadialGradient(x, y, 0, x, y, radius);
    pigment.addColorStop(0, 'rgba(24,40,34,.24)');
    pigment.addColorStop(.5, 'rgba(45,61,52,.09)');
    pigment.addColorStop(1, 'rgba(67,82,72,0)');
    c.fillStyle = pigment;
    c.fillRect(x-radius, y-radius, radius*2, radius*2);
  }
  return stamp;
}
const stamps = Array.from({ length: 7 }, mistStamp);

function disperse(ink: CanvasRenderingContext2D, x: number, y: number, age: number, volume: number, sceneScale: number) {
  const size = Math.sqrt(volume) * sceneScale;
  const seed = x * .137 + y * .091;
  const spread = 1 - Math.exp(-age * 2.6);
  const fade = Math.max(0, 1 - age / lifetime(volume));
  const branches = 2 + Math.floor((1 + Math.sin(seed * 8.1)) * 2.49);
  ink.save();
  ink.translate(x + Math.sin(seed) * age * 5, y + age * 1.7);
  ink.rotate(seed);
  if (volume >= 30) {
    // A broad, overlapping body of pigment connects the thinner drifting edges.
    const body = size * (2 + 44 * spread);
    for (let i = 0; i < 5; i++) {
      const angle = seed + i * 2.4;
      ink.save();
      ink.translate(Math.cos(angle) * body * .42, Math.sin(angle) * body * .32);
      ink.rotate(angle + age * .08);
      ink.globalAlpha = fade * .64;
      ink.drawImage(stamps[i], -body, -body * .7, body * 2, body * 1.4);
      ink.restore();
    }
  }
  for (let branch = 0; branch < branches; branch++) {
    const phase = seed + branch * 7.31;
    const reach = size * (42 + 33 * Math.sin(phase * 1.7)) * spread;
    for (let part = 0; part < 9; part++) {
      const t = part / 8;
      const turn = phase + t * (2.7 * Math.sin(phase * .83) + age * .19);
      const radius = size * (4 + spread * (13 + age * 2 + 10 * Math.cos(phase + t * 4)));
      ink.save();
      ink.translate(Math.cos(turn) * reach * t, Math.sin(turn) * reach * t);
      ink.rotate(turn + t + age * .09);
      ink.globalAlpha = fade * (.3 + .34 * t) / (1 + age * .19);
      ink.drawImage(stamps[(part + branch * 3) % stamps.length], -radius * 1.6, -radius, radius * 3.2, radius * 2);
      ink.restore();
    }
  }
  ink.restore();
}
function paint() {
  cancelAnimationFrame(frame);
  const element = canvas.value;
  const ink = element?.getContext('2d');
  if (!element || !ink || !element.clientWidth || !element.clientHeight) return;
  const ctx = ink;
  const ratio = Math.min(window.devicePixelRatio || 1, 2);
  element.width = Math.round(element.clientWidth * ratio);
  element.height = Math.round(element.clientHeight * ratio);
  const width = element.width / ratio, height = element.height / ratio;
  const sceneScale = Math.sqrt(width * height) / 830;
  const paper = document.createElement('canvas');
  paper.width = element.width;
  paper.height = element.height;
  const wash = paper.getContext('2d')!;
  wash.scale(ratio, ratio);
  const base = wash.createLinearGradient(0, 0, width, height);
  base.addColorStop(0, '#9ba99e');
  base.addColorStop(.48, '#c1c8b9');
  base.addColorStop(1, '#899b90');
  wash.fillStyle = base;
  wash.fillRect(0, 0, width, height);

  let seed = 2863;
  function random() {
    seed = seed * 16807 % 2147483647;
    return seed / 2147483647;
  }
  for (let i = 0; i < 23; i++) {
    const x = random() * width, y = random() * height;
    const radius = (.1 + random() * .29) * Math.max(width, height);
    const pigment = wash.createRadialGradient(x, y, 0, x, y, radius);
    pigment.addColorStop(0, '#526c5b16');
    pigment.addColorStop(.65, '#7687760c');
    pigment.addColorStop(1, '#76877600');
    wash.fillStyle = pigment;
    wash.fillRect(x - radius, y - radius, radius * 2, radius * 2);
  }
  for (let i = 0; i < 8500; i++) {
    wash.fillStyle = i % 2 ? '#533f2310' : '#ffffff42';
    wash.fillRect(random() * width, random() * height, .6 + random() * 2, .5 + random());
  }

  const shade = wash.createLinearGradient(0, height * .64, 0, height);
  shade.addColorStop(0, '#18262100');
  shade.addColorStop(.68, '#18262188');
  shade.addColorStop(1, '#121f1be8');
  wash.fillStyle = shade;
  wash.fillRect(0, height * .64, width, height * .36);

  const clearing = document.createElement('canvas');
  clearing.width = paper.width;
  clearing.height = paper.height;
  const veil = clearing.getContext('2d')!;
  veil.drawImage(paper, 0, 0);
  veil.scale(clearing.width / 2, clearing.height * .39);
  const mask = veil.createRadialGradient(1, .5 / .39, 0, 1, .5 / .39, 1);
  mask.addColorStop(0, 'rgba(0,0,0,.9)');
  mask.addColorStop(.57, 'rgba(0,0,0,.77)');
  mask.addColorStop(1, 'transparent');
  veil.globalCompositeOperation = 'destination-in';
  veil.fillStyle = mask;
  veil.fillRect(0, 0, 2, 1 / .39);

  let lastDraw = -Infinity;
  function draw(now: number) {
    if (now - lastDraw < 1000 / 30) {
      frame = requestAnimationFrame(draw);
      return;
    }
    lastDraw = now;
    const time = now / 1000;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(paper, 0, 0);
    ctx.scale(ratio, ratio);
    if (props.preview || motion.matches) {
      disperse(ctx, width * .29, height * .53, 1.05, 3, sceneScale);
      disperse(ctx, width * .92, height * .22, 1.25, 48, sceneScale);
      ctx.drawImage(clearing, 0, 0, width, height);
      return;
    }
    if (time >= nextDrop) {
      const large = drops.length === 0 || Math.random() < .33;
      const volume = large ? 34 + Math.random() * 44 : .8 + Math.random() * 12;
      let x = Math.random(), y = Math.random();
      if (large) {
        const edge = Math.random() * .09 + .025;
        const inset = Math.random() < .5 ? edge : 1 - edge;
        if (Math.random() < .5) x = inset;
        else y = inset;
      }
      drops.push({ x, y, start: time, volume });
      nextDrop = time + .65 + Math.random() * 2.1;
    }
    for (let i = drops.length - 1; i >= 0; i--) {
      const drop = drops[i];
      const x = drop.x * width, y = drop.y * height, age = time - drop.start;
      if (age >= lifetime(drop.volume)) drops.splice(i, 1);
      else disperse(ctx, x, y, age, drop.volume, sceneScale);
    }
    const age = time - accentStart;
    if (age >= 0 && age < 2.4) {
      const sweep = 1 - Math.exp(-age * 5);
      const strength = Math.min(1, age * 12) * (1 - age / 2.4) ** 1.5;
      ctx.save();
      ctx.translate(width / 2, height * (accentDirection > 0 ? .15 : .83));
      ctx.scale(accentDirection, 1);
      for (let i = 0; i < 24; i++) {
        const t = i / 23;
        const x = (t - .5) * width * .84 * sweep;
        const y = Math.sin(t * 5.3 + accentPhase) * height * .065 * sweep;
        const size = Math.min(width, height) * (.05 + .16 * Math.sin(t * Math.PI)) * (.3 + sweep);
        ctx.save();
        ctx.translate(x, y);
        ctx.rotate(.38 * Math.sin(t * 8 + accentPhase + age));
        ctx.globalAlpha = strength * (.22 + .19 * t);
        ctx.drawImage(stamps[i % stamps.length], -size, -size * .48, size * 2, size * .96);
        ctx.restore();
      }
      ctx.restore();
    }
    ctx.drawImage(clearing, 0, 0, width, height);
    frame = requestAnimationFrame(draw);
  }
  draw(performance.now());
}

onMounted(() => {
  observer = new ResizeObserver(paint);
  if (canvas.value) observer.observe(canvas.value);
  motion.addEventListener('change', paint);
  paint();
});
onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  observer?.disconnect();
  motion.removeEventListener('change', paint);
});
</script>

<template><canvas ref="canvas" aria-hidden="true" /></template>
