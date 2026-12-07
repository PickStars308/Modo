<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';

const props = defineProps<{ text: string; glowColor: string; glowPerCharacter?: boolean }>();
const emit = defineEmits<{ seek: [] }>();
const particleCanvas = ref<HTMLCanvasElement | null>(null);
const textCanvas = ref<HTMLCanvasElement | null>(null);
const motion = matchMedia('(prefers-reduced-motion: reduce)');
let frame = 0;
let observer: ResizeObserver | undefined;
let started = 0;

function draw() {
  cancelAnimationFrame(frame);
  const particleLayer = particleCanvas.value;
  const textLayer = textCanvas.value;
  if (!particleLayer || !textLayer) return;
  const particlesBrush = particleLayer.getContext('2d');
  const textBrush = textLayer.getContext('2d');
  if (!particlesBrush || !textBrush) return;
  const { clientWidth: width, clientHeight: height } = textLayer;
  if (!width || !height) return;
  const ratio = Math.min(devicePixelRatio || 1, 2);
  particleLayer.width = textLayer.width = Math.round(width * ratio);
  particleLayer.height = textLayer.height = Math.round(height * ratio);
  particlesBrush.scale(ratio, ratio);
  textBrush.scale(ratio, ratio);

  const mask = document.createElement('canvas');
  mask.width = width;
  mask.height = height;
  const ink = mask.getContext('2d')!;
  const font = `800 ${Math.min(82, Math.max(30, width * .085))}px system-ui, sans-serif`;
  ink.font = textBrush.font = font;
  ink.textAlign = textBrush.textAlign = 'center';
  ink.textBaseline = textBrush.textBaseline = 'middle';
  textBrush.fillStyle = '#fff2d9';
  const text = props.text.replace(/\s+/g, ' ').trim() || '♪';
  const textWidth = width - 48;
  const glyphs = Array.from(text);
  const naturalWidth = ink.measureText(text).width;
  const fit = Math.min(1, textWidth / Math.max(naturalWidth, 1));
  ink.fillText(text, width / 2, height / 2, textWidth);
  const halo = document.createElement('canvas');
  halo.width = width;
  halo.height = height;
  const haloBrush = halo.getContext('2d');
  let paintedColor = '';
  const data = ink.getImageData(0, 0, width, height).data;
  const particles: { x: number; y: number; dx: number; dy: number; delay: number; color: string; }[] = [];
  const colors = ['#fff4d6', '#ffd089', '#ffa984', '#bbd4ff'];
  for (let y = 0; y < height; y += 3) {
    for (let x = 0; x < width; x += 3) {
      if (data[(y * width + x) * 4 + 3] < 120) continue;
      particles.push({
        x, y, dx: (Math.random() - .5) * 180, dy: (Math.random() - .25) * 90,
        delay: Math.random() * .25, color: colors[particles.length % colors.length],
      });
    }
  }

  const paint = (now: number) => {
    particlesBrush.clearRect(0, 0, width, height);
    textBrush.clearRect(0, 0, width, height);
    const elapsed = motion.matches ? 1 : (now - started) / 1000;
    const hold = Math.max(0, Math.min(1, (elapsed - .48) / .25));
    const impactTime = Math.max(0, elapsed - .44);
    const swing = motion.matches ? 0
      : Math.sin(impactTime * 22) * Math.exp(-impactTime * 4.5) * 24
        + Math.sin(impactTime * 3.1) * Math.min(impactTime * 5, 1) * 4;
    textBrush.globalAlpha = hold;
    if (props.glowColor && haloBrush) {
      if (paintedColor !== props.glowColor) {
        haloBrush.clearRect(0, 0, width, height);
        // Bake the glow from the glyph mask so it does not rely on a WebView filter.
        for (let radius = 2; radius <= 18; radius += 2) {
          haloBrush.globalAlpha = .22 * (1 - radius / 20);
          for (let step = 0; step < 16; step += 1) {
            const angle = step * Math.PI / 8;
            haloBrush.drawImage(mask, Math.cos(angle) * radius, Math.sin(angle) * radius);
          }
        }
        haloBrush.globalAlpha = 1;
        haloBrush.globalCompositeOperation = 'source-in';
        haloBrush.fillStyle = props.glowColor;
        haloBrush.fillRect(0, 0, width, height);
        haloBrush.globalCompositeOperation = 'source-over';
        paintedColor = props.glowColor;
      }
      if (props.glowPerCharacter && !motion.matches) {
        const count = Math.min(glyphs.length, Math.max(0, Math.floor((elapsed - .48) / .055) + 1));
        if (count > 0) {
          const right = count === glyphs.length ? width : width / 2 - naturalWidth * fit / 2
            + ink.measureText(glyphs.slice(0, count).join('')).width * fit;
          textBrush.save();
          textBrush.beginPath();
          textBrush.rect(0, 0, right + swing, height);
          textBrush.clip();
          textBrush.drawImage(halo, swing, 0);
          textBrush.restore();
        }
      } else {
        textBrush.drawImage(halo, swing, 0);
      }
    }
    textBrush.fillText(text, width / 2 + swing, height / 2, textWidth);
    if (hold < 1) {
      for (const particle of particles) {
        const progress = Math.max(0, Math.min(1, (elapsed - particle.delay) / .49));
        if (progress === 0) continue;
        const scatter = (1 - progress) ** 2;
        particlesBrush.fillStyle = particle.color;
        particlesBrush.globalAlpha = Math.min(1, progress * 4) * (1 - hold);
        particlesBrush.fillRect(particle.x + particle.dx * scatter + swing, particle.y + particle.dy * scatter, 2, 2);
      }
    }
    if (!motion.matches) frame = requestAnimationFrame(paint);
  };
  paint(performance.now());
}

function restart() {
  started = performance.now();
  draw();
}
watch(() => props.text, restart, { flush: 'post' });
watch(() => [props.glowColor, props.glowPerCharacter], () => {
  if (motion.matches) draw();
});
onMounted(() => {
  restart();
  observer = new ResizeObserver(draw);
  if (textCanvas.value) observer.observe(textCanvas.value);
  motion.addEventListener('change', draw);
});
onBeforeUnmount(() => {
  cancelAnimationFrame(frame);
  observer?.disconnect();
  motion.removeEventListener('change', draw);
});
</script>

<template>
  <button type="button" class="rail-lyric" :aria-label="text"
    @click="emit('seek')" @keydown.enter.prevent="emit('seek')" @keydown.space.prevent="emit('seek')">
    <canvas ref="textCanvas" aria-hidden="true" />
    <canvas ref="particleCanvas" aria-hidden="true" />
  </button>
</template>

<style scoped>
.rail-lyric {
  position: absolute;
  left: 50%;
  top: 44%;
  transform: translate(-50%, -50%);
  width: min(94%, 1100px);
  height: 156px;
  padding: 0;
  border: 0;
  background: transparent;
  cursor: pointer;
}
canvas { position: absolute; inset: 0; display: block; width: 100%; height: 100%; pointer-events: none; }
.rail-lyric:focus-visible { outline: 1px solid #ffe1b9; }
</style>
