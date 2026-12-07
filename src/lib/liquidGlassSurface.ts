import type { ObjectDirective } from 'vue';
import { glassMaps } from './liquidGlass';
import { isMobile } from './platform';

const svgNS = 'http://www.w3.org/2000/svg';
let nextFilter = 0;
let definitions: SVGDefsElement | undefined;
const cleanups = new WeakMap<HTMLElement, () => void>();

function svgNode<K extends keyof SVGElementTagNameMap>(tag: K, attributes: Record<string, string>): SVGElementTagNameMap[K] {
  const node = document.createElementNS(svgNS, tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  return node;
}

export const liquidGlass: ObjectDirective<HTMLElement, boolean | undefined> = {
  mounted(surface, binding) {
    if (binding.value === false) return;
    surface.classList.add('liquid-glass-optical');
    // No SVG refraction here (Android WebView, Safari, Firefox). Mark the surface
    // so CSS still frosts it with a plain blur; otherwise it would be a bare
    // translucent tint and the panel would look fully transparent.
    if (isMobile || !/Chrom(e|ium)\//.test(navigator.userAgent) ||
        !CSS.supports('backdrop-filter', 'url("#modo-glass")')) {
      surface.classList.add('liquid-glass-flat');
      return;
    }

    if (!definitions) {
      const bank = svgNode('svg', { class: 'liquid-glass-definitions', width: '0', height: '0', 'aria-hidden': 'true', focusable: 'false' });
      definitions = svgNode('defs', {});
      bank.append(definitions);
      document.body.append(bank);
    }
    const id = `modo-liquid-glass-${++nextFilter}`;
    // Surfaces opt into the magnifier pass with data-glass-zoom.
    const withZoom = surface.hasAttribute('data-glass-zoom');
    const filter = svgNode('filter', {
      id, filterUnits: 'userSpaceOnUse', primitiveUnits: 'userSpaceOnUse', x: '0', y: '0', 'color-interpolation-filters': 'sRGB',
    });
    const displacement = svgNode('feImage', { x: '0', y: '0', preserveAspectRatio: 'none', result: 'displacement' });
    const softened = svgNode('feGaussianBlur', { in: 'SourceGraphic', stdDeviation: '.45', edgeMode: 'duplicate', result: 'softened' });
    const refraction = svgNode('feDisplacementMap', {
      in: 'softened', in2: 'displacement', xChannelSelector: 'R', yChannelSelector: 'G', result: 'refracted',
    });
    const zoomImage = withZoom ? svgNode('feImage', { x: '0', y: '0', preserveAspectRatio: 'none', result: 'zoom_map' }) : undefined;
    const zoom = withZoom ? svgNode('feDisplacementMap', {
      in: 'refracted', in2: 'zoom_map', xChannelSelector: 'R', yChannelSelector: 'G', result: 'zoomed',
    }) : undefined;
    const rim = svgNode('feImage', { x: '0', y: '0', preserveAspectRatio: 'none', result: 'rim' });
    const blend = svgNode('feBlend', { in: withZoom ? 'zoomed' : 'refracted', in2: 'rim', mode: 'screen' });
    filter.append(displacement, softened, refraction);
    if (zoomImage && zoom) filter.append(zoomImage, zoom);
    filter.append(rim, blend);
    definitions.append(filter);

    let resizeTimer: number | undefined;
    function measure(): void {
      const width = surface.offsetWidth;
      const height = surface.offsetHeight;
      if (width < 8 || height < 8) return;
      const corner = getComputedStyle(surface).borderTopLeftRadius;
      const amount = Number.parseFloat(corner) || 0;
      const radius = corner.endsWith('%') ? Math.min(width, height) * amount / 100 : amount;
      const maps = glassMaps(width, height, Math.round(radius), withZoom);
      if (!maps) return;
      const sized = zoomImage ? [filter, displacement, rim, zoomImage] : [filter, displacement, rim];
      for (const node of sized) {
        node.setAttribute('width', String(width));
        node.setAttribute('height', String(height));
      }
      displacement.setAttribute('href', maps.displacement);
      rim.setAttribute('href', maps.highlight);
      refraction.setAttribute('scale', String(maps.scale));
      if (zoomImage && zoom && maps.zoom && maps.zoomScale) {
        zoomImage.setAttribute('href', maps.zoom);
        zoom.setAttribute('scale', String(maps.zoomScale));
      }
      surface.style.setProperty('--glass-filter', `url(#${id})`);
      surface.classList.add('has-optics');
    }

    measure();
    const observer = new ResizeObserver(() => {
      window.clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(measure, 85);
    });
    observer.observe(surface);
    cleanups.set(surface, () => {
      observer.disconnect();
      window.clearTimeout(resizeTimer);
      filter.remove();
      surface.style.removeProperty('--glass-filter');
      surface.classList.remove('has-optics');
    });
  },
  updated(surface, binding) {
    if (binding.value === false) return;
    surface.classList.add('liquid-glass-optical');
    if (surface.style.getPropertyValue('--glass-filter')) surface.classList.add('has-optics');
  },
  beforeUnmount(surface) {
    cleanups.get(surface)?.();
    cleanups.delete(surface);
    surface.classList.remove('liquid-glass-optical');
  },
};
