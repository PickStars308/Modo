export interface Accent {
  name: string;
  value: string;
}

export const ACCENTS: Accent[] = [{ name: '月白', value: '#e6e6ec' }];

const KEY = 'modo.accent';
const DEFAULT_ACCENT = ACCENTS[0].value;

export function getAccent(): string {
  const stored = localStorage.getItem(KEY);
  return ACCENTS.some((item) => item.value === stored) ? (stored as string) : DEFAULT_ACCENT;
}

export function applyAccent(value: string): void {
  localStorage.setItem(KEY, value);
  document.documentElement.style.setProperty('--accent', value);
}
