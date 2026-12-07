import { ref, watch } from 'vue';
export const fpsDebugEnabled = ref(localStorage.getItem('modo.fpsDebug') === 'true');
watch(fpsDebugEnabled, value => localStorage.setItem('modo.fpsDebug', String(value)));