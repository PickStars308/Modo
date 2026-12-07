import { GLYPHS, type Glyph } from './helloGlyphs';

export interface LaidOutStroke {
  
  d: string;
  
  key: string;
}

export interface TextLayout {
  strokes: LaidOutStroke[];
  
  width: number;
}

const FALLBACK_ADVANCE = 8;

export function shiftPath(d: string, dx: number): string {
  let index = 0;
  return d.replace(/-?\d*\.?\d+/g, (token) => {
    const value = Number(token);
    const shifted = index % 2 === 0 ? value + dx : value;
    index += 1;
    return String(Math.round(shifted * 100) / 100);
  });
}

export function layoutText(text: string): TextLayout {
  const strokes: LaidOutStroke[] = [];
  let cursor = 0;
  let index = 0;

  for (const char of text) {
    const glyph: Glyph | undefined = GLYPHS[char] ?? GLYPHS[char.toLowerCase()];
    if (!glyph) {
      cursor += FALLBACK_ADVANCE;
      continue;
    }
    for (const d of glyph.strokes) {
      strokes.push({ d: shiftPath(d, cursor), key: `${char}-${index++}` });
    }
    cursor += glyph.advance;
  }

  return { strokes, width: cursor };
}
