import { ref, watch } from 'vue';

const KEY = 'modo.easterEgg';

export const easterEggEnabled = ref(localStorage.getItem(KEY) === '1');

watch(easterEggEnabled, (value) => {
  localStorage.setItem(KEY, value ? '1' : '0');
});

export function isEasterEggSong(name: string): boolean {
  return name.includes('朋友的酒') || name.includes('邦友的酒');
}
