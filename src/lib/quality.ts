import { reactive } from 'vue';

export interface Quality {
  id: string;
  name: string;
  br: number;
  level: string;
}

const NETEASE: Quality[] = [
  { id: 'standard', name: '标准', br: 128000, level: 'standard' },
  { id: 'high', name: '较高', br: 192000, level: 'higher' },
  { id: 'exhigh', name: '极高', br: 320000, level: 'exhigh' },
  { id: 'lossless', name: '无损', br: 999000, level: 'lossless' },
  { id: 'hires', name: 'Hi-Res', br: 1999000, level: 'hires' },
  { id: 'jyeffect', name: '高清臻音', br: 1999000, level: 'jyeffect' },
  { id: 'dolby', name: '杜比全景声', br: 1999000, level: 'dolby' },
  { id: 'vivid', name: '臻音全景声', br: 1999000, level: 'vivid' },
  { id: 'jymaster', name: '超清母带', br: 1999000, level: 'jymaster' },
  { id: 'sky', name: '沉浸环绕声', br: 1999000, level: 'sky' },
];

const QQ: Quality[] = [
  { id: '128', name: '标准', br: 128000, level: '128' },
  { id: '320', name: '高品质', br: 320000, level: '320' },
  { id: 'flac', name: '无损', br: 999000, level: 'flac' },
  { id: 'ape', name: 'APE 实验', br: 1999000, level: 'ape' },
];

const KUGOU: Quality[] = [
  { id: '128', name: '标准', br: 128000, level: '128' },
  { id: '320', name: '高品质', br: 320000, level: '320' },
  { id: 'flac', name: 'FLAC 无损', br: 0, level: 'flac' },
  { id: 'high', name: '高解析无损', br: 0, level: 'high' },
  { id: 'multitrack', name: '多轨音质', br: 0, level: 'multitrack' },
  { id: 'viper_atmos', name: '蝰蛇全景声', br: 0, level: 'viper_atmos' },
  { id: 'viper_tape', name: '蝰蛇母带', br: 0, level: 'viper_tape' },
  { id: 'viper_clear', name: '蝰蛇超清', br: 0, level: 'viper_clear' },
  { id: 'super', name: 'DSD', br: 0, level: 'super' },
];

export const QUALITY_SETS: Record<string, Quality[]> = { netease: NETEASE, qq: QQ, kugou: KUGOU };

const DEFAULTS: Record<string, string> = { netease: 'exhigh', qq: '320' };

function key(platform: string): string {
  return `modo.quality.${platform}`;
}

function read(platform: string): string {
  const list = QUALITY_SETS[platform] ?? NETEASE;
  const stored = localStorage.getItem(key(platform));
  if (stored && list.some((item) => item.id === stored)) return stored;
  if (platform === 'netease') {
    const legacy = localStorage.getItem('modo.quality');
    if (legacy && list.some((item) => item.id === legacy)) return legacy;
  }
  return DEFAULTS[platform] ?? list[0].id;
}

export const qualityByPlatform = reactive<Record<string, string>>({});

export function qualitiesFor(platform: string): Quality[] {
  return QUALITY_SETS[platform] ?? NETEASE;
}

export function qualityIdFor(platform: string): string {
  if (!qualityByPlatform[platform]) qualityByPlatform[platform] = read(platform);
  return qualityByPlatform[platform];
}

export function currentQualityFor(platform: string): Quality {
  const list = qualitiesFor(platform);
  return list.find((item) => item.id === qualityIdFor(platform)) ?? list[0];
}

export function setQualityFor(platform: string, id: string): void {
  if (!qualitiesFor(platform).some((item) => item.id === id)) return;
  qualityByPlatform[platform] = id;
  localStorage.setItem(key(platform), id);
}
