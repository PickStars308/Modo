<script setup lang="ts">
import { liquidGlass as vLiquidGlass } from '../lib/liquidGlassSurface';
import { invoke } from '@tauri-apps/api/core';
defineOptions({ name: 'HomeView' });
import { computed, nextTick, onActivated, onBeforeUnmount, onMounted, reactive, ref, shallowRef, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import CoverCanvas from '../components/CoverCanvas.vue';
import GuestHome from '../components/GuestHome.vue';
import LiquidGlass from '../components/LiquidGlass.vue';
import {
  fetchCoverColor,
  fetchImageData,
  fetchPlaylists,
  fetchLikedTracks,
  likeTrack,
  editPlaylistTracks,
  fetchLyric,
  fetchSessionOrNull,
  fetchSongUrl,
  fetchHotSearch,
  fetchSearchSuggestions,
  openSearchItem,
  searchCatalog,
  searchPlatform,
  SEARCH_KINDS,
  type SearchItem,
  type SearchKind,
  type SearchPlatform,
  fetchDailyRecommend,
  fetchTracks,
  submitPlayState,
  fetchToplist,
  qqLoginStatusOrNull,
  qqMusicCatalog,
  qqMusicTracks,
  qqMusicUrl,
  qqMusicApe,
  fetchQqLyric,
  qqMusicProfile,
  kugouLoginStatus,
  kugouLogout,
  kugouUserPlaylists,
  kugouRankCatalog,
  kugouRankTracks,
  fetchKugouLyric,
  kugouDaily,
  kugouPlaylistTracks,
  kugouUrl,
  kugouClimax,
  qishuiCatalog,
  qishuiMyPlaylists,
  qishuiRecentPlayed,
  qishuiTracks,
  qishuiUrl,
  qishuiAudio,
  qishuiLyric,
  qishuiStatus,
  qishuiLogout,
  type QishuiSession,
  logout,
  qqLogout,
  type Playlist,
  type QqSession,
  type Session,
  type Track,
} from '../lib/api';
import { customBackground, customBackgroundApplied, customBackgroundEnabled, customBackgroundImage, customBackgroundInterval, randomBackgroundTransition, backgroundTransition, useBackgroundSlideshow, DEFAULT_LYRIC_THEME, flowLyricStyle, getLyricGlow, loadCustomBackground, lyricTheme, orbitAnchor, resolveGlowColor } from '../lib/lyricTheme';
import { resolveLyricTheme } from '../lib/lyricThemeComponent';
import { desktopWallpaperEnabled, wallpaperChannelName, type WallpaperMessage } from '../lib/desktopWallpaper';
import {
  closeFloatingPlayer, floatingChannelName, openFloatingPlayer,
  type FloatingIncoming, type FloatingOutgoing, type FloatingState,
} from '../lib/floatingPlayer';
import { minimizeWindow } from '../lib/window';
import PlayerBar from '../components/PlayerBar.vue';
import PlatformIcon from '../components/PlatformIcon.vue';
import logoMark from '../assets/logo-mark.png';
import PlaybackTrackList from '../components/PlaybackTrackList.vue';
import SideDrawer from '../components/SideDrawer.vue';
import LyricThemeDrawer from '../components/LyricThemeDrawer.vue';
import LyricSceneBackdrop from '../components/LyricSceneBackdrop.vue';
import LyricsEasterEggTheme from '../components/LyricsEasterEggTheme.vue';
import { qualitiesFor, qualityIdFor, currentQualityFor, setQualityFor } from '../lib/quality';
import { comboFromEvent, recordingShortcut, shortcuts, type ShortcutAction } from '../lib/shortcuts';
import { listenGlobalShortcut, syncGlobalShortcuts } from '../lib/globalShortcuts';
import { easterEggEnabled, isEasterEggSong } from '../lib/easterEgg';
import { isAndroid, isMobile } from '../lib/platform';

const router = useRouter();
const route = useRoute();
const neteaseSession = ref<Session>({ loggedIn: false, nickname: '', avatar: '', userId: 0, vipType: 0 });
const qqSession = ref<QqSession>({ loggedIn: false, nickname: '', avatar: '', userId: 0, vipType: 0 });
const kugouSession = ref({ loggedIn: false, userId: '', nickname: '', avatar: '' });
const qishuiSession = ref<QishuiSession>({ loggedIn: false, nickname: '', avatar: '', userId: '' });
const kugouDailyCache = ref<Track[]>([]);
const likedCache = ref<Track[]>([]);
const likedReady = ref(false);
const likePending = ref(false);
const LIKED_ID = -102;

const canLikeCurrent = computed(() => {
  const track = nowPlaying.value;
  if (!track || !likedReady.value) return false;
  if (activePlatform.value === 'netease') return neteaseSession.value.loggedIn && !track.source && track.id > 0;
  if (activePlatform.value === 'kugou') return kugouSession.value.loggedIn && track.source === 'kugou' && !!track.hash;
  return activePlatform.value === 'qq' && qqSession.value.loggedIn && track.source === 'qq' && !!track.mid;
});
const currentLiked = computed(() => {
  const track = nowPlaying.value;
  return !!track && likedCache.value.some(item =>
    track.source === 'kugou' && item.source === 'kugou'
      ? (Boolean(track.albumAudioId) && track.albumAudioId === item.albumAudioId)
        || (!!track.hash && track.hash.toLowerCase() === item.hash?.toLowerCase())
      : trackKey(item) === trackKey(track));
});

function likedPlaylist(songs: Track[], existing?: Playlist): Playlist {
  const cover = songs.find(song => song.cover)?.cover ?? '';
  return { ...(existing ?? { id: LIKED_ID, name: '我喜欢的音乐' }), cover, count: songs.length, liked: true };
}

function syncLikedPlaylist(songs: Track[]): void {
  likedCache.value = songs;
  const existing = playlists.value.find(item => item.liked);
  const entry = likedPlaylist(songs, existing);
  playlists.value = existing
    ? playlists.value.map(item => item.id === existing.id ? entry : item)
    : [entry, ...playlists.value];
  if (mode.value === 'songs' && selectedPlaylist.value.id === entry.id) {
    tracks.value = songs;
    activeTrack.value = Math.max(0, Math.min(activeTrack.value, songs.length - 1));
    loadImages(songs);
  }
  void loadImage(entry.cover);
}

const editablePlaylists = computed(() =>
  playlists.value.filter((item) => item.id > 0 && item.editable === true));

async function saveToPlaylist(playlistId: number): Promise<void> {
  const track = nowPlaying.value;
  const target = editablePlaylists.value.find(item => item.id === playlistId);
  if (!track?.id || activePlatform.value !== 'netease' || !!track.source || !neteaseSession.value.loggedIn || !target) return;
  const request = platformToken;
  let added: boolean;
  try {
    added = await editPlaylistTracks(playlistId, track.id);
  } catch (error) {
    if (request === platformToken) showToast('收藏失败', String(error));
    return;
  }
  if (request !== platformToken) return;
  if (!added) {
    showToast('已收藏', `歌曲已在《${target.name}》中`);
    return;
  }
  showToast('已收藏', `已加入《${target.name}》`);
  playlists.value = playlists.value.map((item) =>
    item.id === playlistId
      ? { ...item, count: item.count + 1, cover: item.cover || track.cover || '' }
      : item);
  loadImages(playlists.value);
}

async function toggleLike(): Promise<void> {
  const track = nowPlaying.value;
  if (!track || !canLikeCurrent.value || likePending.value) return;
  const request = platformToken;
  const platform = activePlatform.value;
  const next = !currentLiked.value;
  likePending.value = true;
  try {
    if (platform === 'kugou') {
      const songs = await invoke<Track[]>('kugou_set_track_liked', {
        hash: track.hash, name: track.name, albumId: track.albumId ?? 0, albumAudioId: track.albumAudioId ?? 0, liked: next,
      });
      if (request === platformToken && activePlatform.value === 'kugou') {
        syncLikedPlaylist(songs.map(song => ({ ...song, source: 'kugou' })));
      }
      return;
    }
    if (platform === 'qq') {
      await invoke('qq_set_track_liked', { mid: track.mid, liked: next });
    } else if (await likeTrack(track.id, next) !== next) {
      throw new Error('网易云未确认红心状态');
    }
    if (request !== platformToken || platform !== activePlatform.value) return;
    const other = likedCache.value.filter(item => trackKey(item) !== trackKey(track));
    syncLikedPlaylist(next ? [track, ...other] : other);
    if (platform === 'netease' && next && !track.cover && neteaseSession.value.userId) {
      try {
        const refreshed = await fetchLikedTracks(neteaseSession.value.userId);
        if (request !== platformToken || platform !== activePlatform.value) return;
        const liked = refreshed.find(item => trackKey(item) === trackKey(track));
        if (liked?.cover) syncLikedPlaylist([liked, ...other]);
      } catch {
      }
    }
  } catch (error) {
    showToast('红心操作失败', String(error));
  } finally {
    likePending.value = false;
  }
}
const qishuiRecentCache = ref<Track[]>([]);

const platforms = [
  { id: 'netease', name: '网易云音乐', mark: '易', desktopOnly: false },
  { id: 'qq', name: 'QQ音乐', mark: 'Q', desktopOnly: false },
  { id: 'kugou', name: '酷狗音乐', mark: '狗', desktopOnly: false },
  { id: 'qishui', name: '汽水音乐', mark: '水', desktopOnly: false },
];
const unavailable = (platform: { desktopOnly: boolean }): boolean => isMobile && platform.desktopOnly;

const storedPlatform = localStorage.getItem('modo.platform') ?? '';
const activePlatform = ref(platforms.some((item) => item.id === storedPlatform) ? storedPlatform : 'netease');
watch(activePlatform, (id) => localStorage.setItem('modo.platform', id));
const qualities = computed(() => qualitiesFor(activePlatform.value));
// Cover wall zoom, shared by the desktop wheel and the mobile pinch gesture.
const COVER_ZOOM_KEY = 'modo.coverZoom';
const savedCoverZoom = Number.parseFloat(localStorage.getItem(COVER_ZOOM_KEY) ?? '');
const coverZoom = ref(Number.isFinite(savedCoverZoom) && savedCoverZoom > 0 ? savedCoverZoom : 1);
function setCoverZoom(value: number): void {
  const clamped = Math.min(1.3, Math.max(0.35, value));
  coverZoom.value = clamped;
  localStorage.setItem(COVER_ZOOM_KEY, String(clamped));
}
const quality = computed(() => qualityIdFor(activePlatform.value));
const currentQuality = computed(() => currentQualityFor(activePlatform.value));
const playQuality = computed(() => currentQualityFor('netease'));

const menuOpen = ref(false);
const current = computed(() => platforms.find((item) => item.id === activePlatform.value) ?? platforms[0]);
const loggedIn = computed(() => {
  if (activePlatform.value === 'netease') return neteaseSession.value.loggedIn;
  if (activePlatform.value === 'qq') return qqSession.value.loggedIn;
  if (activePlatform.value === 'kugou') return kugouSession.value.loggedIn;
  if (activePlatform.value === 'qishui') return qishuiSession.value.loggedIn;
  return false;
});
const sceneTheme = computed(() => loggedIn.value ? lyricTheme.value : DEFAULT_LYRIC_THEME);
const nickname = computed(() => {
  if (!loggedIn.value) return '';
  if (activePlatform.value === 'qq') {
    return qqSession.value.nickname || (qqSession.value.userId ? String(qqSession.value.userId) : '');
  }
  if (activePlatform.value === 'qishui') return qishuiSession.value.nickname || '汽水音乐';
  if (activePlatform.value === 'kugou') {
    return kugouSession.value.nickname || kugouSession.value.userId || '酷狗音乐用户';
  }
  return neteaseSession.value.nickname;
});
const avatar = computed(() => {
  if (!loggedIn.value) return '';
  if (activePlatform.value === 'qq') return qqSession.value.avatar;
  if (activePlatform.value === 'qishui') return qishuiSession.value.avatar;
  if (activePlatform.value === 'kugou') return kugouSession.value.avatar;
  return neteaseSession.value.avatar;
});
const vipType = computed(() => {
  if (!loggedIn.value) return 0;
  return activePlatform.value === 'qq' ? qqSession.value.vipType : neteaseSession.value.vipType;
});

const mode = ref<'playlists' | 'songs' | 'search'>('playlists');
const playlists = ref<Playlist[]>([]);
const tracks = ref<Track[]>([]);
const playbackQueue = ref<Track[]>([]);
const queueOpen = ref(false);
const sceneSettingsOpen = ref(false);
const lyricStylesOpen = ref(false);
const orbitAnchorsOpen = ref(false);
const songSearchOpen = ref(false);
const songSearchBox = ref<HTMLElement>();
const songSearchInput = ref<HTMLInputElement>();
let searchViewportHeight = 0;
let searchKeyboardShown = false;
const songQuery = ref('');
const searchResults = ref<Partial<Record<SearchKind, SearchItem[]>>>({});
const searchKind = ref<SearchKind>('song');
const searchIndex = ref(0);
const searchTitle = ref('');
const resultsPlatform = ref<SearchPlatform | null>(null);
const searchReturn = ref(false);
const searchDetailLoading = ref(false);
const searchFailures = ref<SearchKind[]>([]);
const hotSearchOpen = ref(false);
const hotTerms = ref<string[]>([]);
const hotStatus = ref('');
const searchSuggestions = ref<string[]>([]);
const hotCache = new Map<SearchPlatform, string[]>();
const pendingHot = new Map<SearchPlatform, Promise<string[]>>();
const songSearchStatus = ref('');
const searchPending = ref(false);
let searchRequest = 0;
const searchPageQuery = ref('');
const searchPageOpen = ref(false);
const searchPageSuggestions = ref<string[]>([]);
const searchPageInput = ref<HTMLInputElement>();

const searchablePlatform = computed(() => searchPlatform(activePlatform.value));

async function showHotSearch(): Promise<void> {
  if (!loggedIn.value) return;
  hotSearchOpen.value = true;
  if (songSearchStatus.value) return;
  const platform = searchPlatform(activePlatform.value);
  hotTerms.value = [];
  if (!platform) {
    hotStatus.value = '当前平台暂无热搜';
    return;
  }
  hotStatus.value = '加载热搜…';
  try {
    const cached = hotCache.get(platform);
    let request = pendingHot.get(platform);
    if (!cached && !request) {
      request = fetchHotSearch(platform).then(terms => {
        if (terms.length) hotCache.set(platform, terms);
        return terms;
      }).finally(() => pendingHot.delete(platform));
      pendingHot.set(platform, request);
    }
    const terms = cached ?? await request!;
    if (activePlatform.value !== platform || !songSearchOpen.value) return;
    hotTerms.value = terms;
    hotStatus.value = terms.length ? '' : '暂无热搜';
  } catch {
    if (activePlatform.value === platform && songSearchOpen.value) hotStatus.value = '热搜暂不可用';
  }
}

function onSearchFocusOut(event: FocusEvent): void {
  const container = event.currentTarget as HTMLElement;
  if (!searchPending.value && !container.contains(event.relatedTarget as Node | null)) closeSongSearch();
}

function onSearchOutside(event: PointerEvent): void {
  if (songSearchOpen.value && !songSearchBox.value?.contains(event.target as Node)) closeSongSearch();
}

function onSearchViewportResize(): void {
  if (!songSearchOpen.value) return;
  const height = window.visualViewport?.height ?? window.innerHeight;
  if (searchViewportHeight - height > 100) searchKeyboardShown = true;
  else if (searchKeyboardShown && height >= searchViewportHeight - 55 && !searchPending.value) closeSongSearch();
}

async function findSongs(keywordInput: string = songQuery.value): Promise<void> {
  const keyword = keywordInput.trim();
  if (!keyword || !loggedIn.value) return;
  const request = ++searchRequest;
  const platform = searchPlatform(activePlatform.value);
  if (!platform) {
    songSearchStatus.value = '当前平台尚未接入搜索。';
    return;
  }
  hotSearchOpen.value = false;
  searchPending.value = true;
  songSearchStatus.value = '搜索中…';
  const results = await Promise.allSettled(SEARCH_KINDS.map(kind => searchCatalog(platform, keyword, kind.id)));
  if (request !== searchRequest) return;
  searchPending.value = false;
  const matches: Partial<Record<SearchKind, SearchItem[]>> = {};
  const failures: SearchKind[] = [];
  for (const [index, result] of results.entries()) {
    const kind = SEARCH_KINDS[index].id;
    if (result.status === 'fulfilled') matches[kind] = result.value;
    else failures.push(kind);
  }
  if (failures.length === SEARCH_KINDS.length) {
    songSearchStatus.value = '搜索失败，请稍后重试。';
    return;
  }
  searchResults.value = matches;
  searchFailures.value = failures;
  searchTitle.value = keyword;
  resultsPlatform.value = platform;
  searchKind.value = SEARCH_KINDS.find(kind => matches[kind.id]?.length)?.id ?? 'song';
  searchIndex.value = 0;
  searchReturn.value = false;
  songSearchInput.value?.blur();
  mode.value = 'search';
  loadAround(0, matches[searchKind.value] ?? []);
}

function submitSearchPage(): void {
  const keyword = searchPageQuery.value.trim();
  if (!keyword || !loggedIn.value) return;
  searchPageOpen.value = false;
  if (keyword === searchTitle.value.trim()) {
    searchKind.value = SEARCH_KINDS.find(kind => searchResults.value[kind.id]?.length)?.id ?? searchKind.value;
    searchIndex.value = 0;
    loadAround(0, searchItems.value);
  } else {
    void findSongs(keyword);
  }
  searchPageInput.value?.blur();
}

function clearSearchPage(): void {
  searchPageQuery.value = '';
  searchPageSuggestions.value = [];
  searchPageOpen.value = false;
  searchPageInput.value?.focus();
}

function closeSearchPageSuggest(): void {
  searchPageOpen.value = false;
  searchPageSuggestions.value = [];
}

function onSearchPageFocusOut(event: FocusEvent): void {
  if (!searchPending.value && !(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node | null)) {
    closeSearchPageSuggest();
  }
}

watch(
  [() => mode.value, searchTitle, activePlatform],
  ([currentMode]) => {
    if (currentMode !== 'search') {
      closeSearchPageSuggest();
      return;
    }
    searchPageQuery.value = searchTitle.value;
  },
  { immediate: true },
);

watch([searchPageQuery, searchPageOpen, searchablePlatform, searchPending], ([query, open, provider, pending], _, onCleanup) => {
  const keyword = query.trim();
  searchPageSuggestions.value = [];
  if (!open || !provider || !keyword || pending || !loggedIn.value) return;
  let cancelled = false;
  const timer = window.setTimeout(async () => {
    try {
      const terms = await fetchSearchSuggestions(provider, keyword);
      if (!cancelled) searchPageSuggestions.value = terms;
    } catch {
      // 拿不到联想词就保持下拉关闭。
    }
  }, 240);
  onCleanup(() => {
    cancelled = true;
    window.clearTimeout(timer);
  });
});

function closeSongSearch(): void {
  searchRequest++;
  songSearchOpen.value = false;
  songQuery.value = '';
  hotSearchOpen.value = false;
  searchPending.value = false;
  songSearchStatus.value = '';
}

function showSongSearch(): void {
  if (!loggedIn.value) return;
  menuOpen.value = false;
  searchViewportHeight = window.visualViewport?.height ?? window.innerHeight;
  searchKeyboardShown = false;
  songSearchOpen.value = true;
  void nextTick(() => songSearchInput.value?.focus());
}

watch(songQuery, () => {
  if (!songSearchStatus.value) return;
  searchRequest++;
  searchPending.value = false;
  songSearchStatus.value = '';
}, { flush: 'sync' });

watch([songQuery, songSearchOpen, activePlatform, searchPending], ([query, open, platform, pending], _, onCleanup) => {
  const keyword = query.trim();
  const provider = searchPlatform(platform);
  searchSuggestions.value = [];
  if (!open || !provider || !keyword || pending || !loggedIn.value) return;
  let cancelled = false;
  const timer = window.setTimeout(async () => {
    try {
      const terms = await fetchSearchSuggestions(provider, keyword);
      if (!cancelled) searchSuggestions.value = terms;
    } catch {
      // Leave the dropdown closed if the provider returns no suggestions.
    }
  }, 240);
  onCleanup(() => {
    cancelled = true;
    window.clearTimeout(timer);
  });
});

function chooseQueuedSong(track: Track, queue: Track[]): void {
  queueOpen.value = false;
  closeSongSearch();
  void play(track, queue);
}

function selectSearchKind(kind: SearchKind): void {
  searchKind.value = kind;
  searchIndex.value = 0;
  loadAround(0, searchResults.value[kind] ?? []);
}
const activePlaylist = ref(0);
const activeTrack = ref(0);
const failedTracks = new Set<string>();
let skippedStreak = 0;

function trackKey(track: Track): string {
  if (track.source === 'kugou') return `kg:${track.hash || track.id}`;
  if (track.source === 'qishui') return `qs:${track.qishuiId || track.id}`;
  return track.source === 'qq' ? `qq:${track.mid ?? ''}` : `ne:${track.id}`;
}

const placeholderPlaylists = computed<Playlist[]>(() => [
  { id: -1, name: loggedIn.value ? '无音乐' : '未登录', cover: '', count: 0 },
]);

const playlistItems = computed(() => (playlists.value.length > 0 ? playlists.value : placeholderPlaylists.value));
const searchItems = computed(() => searchResults.value[searchKind.value] ?? []);
const selectedSearchItem = computed(() => searchItems.value[searchIndex.value]);
const items = computed(() => mode.value === 'songs' ? tracks.value : mode.value === 'search' ? searchItems.value : playlistItems.value);
const active = computed(() => mode.value === 'songs' ? activeTrack.value : mode.value === 'search' ? searchIndex.value : activePlaylist.value);
const coverCards = computed(() => items.value.map(item => ({
  key: 'artist' in item ? trackKey(item) : item.id,
  name: item.name,
  cover: item.cover,
  subtitle: 'artist' in item ? item.artist : 'subtitle' in item ? item.subtitle
    : item.count ? `${item.count} 首` : loggedIn.value ? '暂无音乐' : '登录后同步歌单',
})));
const coverToolbar = ref<HTMLElement>();
const coverToolbarHeight = ref(52);
watch(coverToolbar, (toolbar, _, cleanup) => {
  if (!toolbar) return;
  const measure = () => { coverToolbarHeight.value = toolbar.offsetHeight; };
  const observer = new ResizeObserver(measure);
  observer.observe(toolbar);
  measure();
  cleanup(() => observer.disconnect());
}, { flush: 'post' });
const selectedPlaylist = computed(() => playlistItems.value[activePlaylist.value] ?? placeholderPlaylists.value[0]);
const selectedTrack = computed(() => tracks.value[activeTrack.value] ?? null);
const selectedCover = computed(() =>
  mode.value === 'songs' ? selectedTrack.value?.cover ?? '' : mode.value === 'search' ? selectedSearchItem.value?.cover ?? '' : selectedPlaylist.value.cover,
);
const images = reactive<Record<string, string>>({});
const readyArtwork = reactive(new Set<string>());
const unavailableArtwork = reactive(new Set<string>());
const cache = new Map<string, string>();
const colorCache = reactive(new Map<string, string>());
const lyricGlow = computed(() => getLyricGlow(sceneTheme.value));
const lyricGlowColor = computed(() => resolveGlowColor(lyricGlow.value, colorCache.get(nowPlaying.value?.cover || selectedCover.value)));

function averageColor(source: string): Promise<string> {
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () => {
      const canvas = document.createElement('canvas');
      canvas.width = 16;
      canvas.height = 16;
      const context = canvas.getContext('2d');
      if (!context) {
        resolve('');
        return;
      }
      context.drawImage(image, 0, 0, 16, 16);
      const pixels = context.getImageData(0, 0, 16, 16).data;
      let red = 0;
      let green = 0;
      let blue = 0;
      let count = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        red += pixels[index];
        green += pixels[index + 1];
        blue += pixels[index + 2];
        count += 1;
      }
      const channel = (value: number) => Math.round(value / count).toString(16).padStart(2, '0');
      resolve('#' + channel(red) + channel(green) + channel(blue));
    };
    image.onerror = () => resolve('');
    image.src = source;
  });
}

function sized(url: string, size: number): string {
  if (!url) return '';
  return url + (url.includes('?') ? '&' : '?') + 'param=' + size + 'y' + size;
}
const pending = new Set<string>();
const glow = ref('');
const audio = new Audio();
const playbackRates = [.5, .75, 1, 1.25, 1.5, 1.75, 2];
const savedPlaybackRate = Number(localStorage.getItem('modo.playbackRate') ?? 1);
const playbackRate = ref(playbackRates.includes(savedPlaybackRate) ? savedPlaybackRate : 1);
watch(playbackRate, (rate) => {
  audio.defaultPlaybackRate = rate;
  audio.playbackRate = rate;
  localStorage.setItem('modo.playbackRate', String(rate));
}, { immediate: true, flush: 'sync' });
audio.crossOrigin = 'anonymous';
let pendingTrack: Track | null = null;
audio.addEventListener('error', () => {
  if (pendingTrack && pendingTrack.source !== 'kugou') {
    const failed = pendingTrack;
    pendingTrack = null;
    skipUnplayable(failed, `《${failed.name}》无法播放，已自动跳过`);
  }
});
let lastPersist = 0;
const playing = ref(false);
const progress = ref(0);
const toasts = ref<Array<{ id: number; title: string; message: string; loading?: boolean }>>([]);
const toastTimers = new Map<number, number>();

function dropToast(id: number): void {
  const timer = toastTimers.get(id);
  if (timer !== undefined) {
    window.clearTimeout(timer);
    toastTimers.delete(id);
  }
  toasts.value = toasts.value.filter((item) => item.id !== id);
}

function showToast(title: string, message: string): void {
  const id = Date.now() + Math.random();
  toasts.value = [...toasts.value, { id, title, message }];
  toastTimers.set(id, window.setTimeout(() => dropToast(id), 3200));
}


function showLoadingToast(title: string, message: string): number {
  const id = Date.now() + Math.random();
  toasts.value = [...toasts.value, { id, title, message, loading: true }];
  return id;
}
function showBackgroundLoading(): () => void {
  const id = showLoadingToast('自定义背景', '处理中…');
  return () => dropToast(id);
}

let resumeAt = -1;
const nowPlaying = ref<Track | null>(null);
const videoTheme = computed(() =>
  loggedIn.value && easterEggEnabled.value && isEasterEggSong(nowPlaying.value?.name ?? ''));
const currentTime = ref(0);
const lyricLines = ref<Array<{ time: number; text: string }>>([]);
const activeLine = computed(() => {
  const time = currentTime.value;
  let index = 0;
  for (let i = 0; i < lyricLines.value.length; i += 1) {
    if (lyricLines.value[i].time <= time) index = i;
  }
  return index;
});
const lyricTrackId = ref<number | string>(0);
const showLyrics = ref(false);
const sceneVisible = computed(() => showLyrics.value && router.currentRoute.value.path === '/');
const sceneLines = computed(() => sceneVisible.value ? lyricLines.value : []);
watch([mode, activePlatform, sceneVisible, loggedIn], () => closeSongSearch());
const immersive = ref(false);
const panelHidden = ref(false);
let hideTimer: number | undefined;
let hoveredControls: EventTarget | null = null;
let pressedControl: number | undefined;
let unlistenGlobalShortcut: (() => void) | undefined;
let lastGlobalShortcut = 0;
let frame = 0;
let startTick: () => void = () => {};

function schedulePanelHide(): void {
  window.clearTimeout(hideTimer);
  if (!playing.value || hoveredControls || pressedControl !== undefined ||
      queueOpen.value || sceneSettingsOpen.value || lyricStylesOpen.value || orbitAnchorsOpen.value) return;
  hideTimer = window.setTimeout(() => {
    panelHidden.value = true;
  }, 3000);
}

function revealControls(): void {
  panelHidden.value = false;
  schedulePanelHide();
}

function onControlPointerEnter(event: PointerEvent): void {
  if (event.pointerType === 'touch') return;
  hoveredControls = event.currentTarget;
  revealControls();
}

function onControlPointerLeave(event: PointerEvent): void {
  if (hoveredControls !== event.currentTarget) return;
  hoveredControls = null;
  schedulePanelHide();
}

function onControlPress(event: PointerEvent): void {
  pressedControl = event.pointerId;
  revealControls();
}

function onControlRelease(event: PointerEvent): void {
  if (pressedControl !== event.pointerId) return;
  pressedControl = undefined;
  schedulePanelHide();
}

function onRevealPointer(event: PointerEvent): void {
  if (event.type === 'pointermove' && event.pointerType === 'touch') return;
  if (panelHidden.value && (event.clientY >= window.innerHeight - 120 ||
      (showLyrics.value && event.clientY <= 120))) revealControls();
}

function resetControlInteraction(): void {
  hoveredControls = null;
  pressedControl = undefined;
  schedulePanelHide();
}

watch(playing, revealControls);
watch([showLyrics, immersive, () => router.currentRoute.value.path], () => {
  if (router.currentRoute.value.path !== '/' && showLyrics.value) closeLyrics();
  resetControlInteraction();
  revealControls();
});
watch([queueOpen, sceneSettingsOpen, lyricStylesOpen, orbitAnchorsOpen], () => {
  hoveredControls = null;
  schedulePanelHide();
});
const storedMode = localStorage.getItem('modo.playmode') || 'order';
const playMode = ref(storedMode === 'repeat' || storedMode === 'list' ? 'order' : storedMode);
const storedVolume = localStorage.getItem('modo.volume');
const parsedVolume = storedVolume === null ? Number.NaN : Number(storedVolume);
const volume = ref(
  Number.isNaN(parsedVolume) ? 0.5 : Math.min(1, Math.max(0, parsedVolume)),
);
audio.volume = volume.value;
const fadeIn = ref(Number(localStorage.getItem('modo.fadein') ?? '0.46'));
const fadeOut = ref(Number(localStorage.getItem('modo.fadeout') ?? '0.42'));



function cycleMode(): void {
  const order = ['order', 'one', 'shuffle'];
  const index = order.indexOf(playMode.value);
  playMode.value = order[(index + 1) % order.length];
  localStorage.setItem('modo.playmode', playMode.value);
}

let fadeGeneration = 0;
function restoreVolume(): void {
  fadeGeneration += 1;
  audio.volume = Math.min(1, Math.max(0, volume.value));
}
function fadeToValue(target: number, ms: number, done?: () => void): void {
  const generation = ++fadeGeneration;
  const goal = Math.min(1, Math.max(0, target));
  const start = Math.min(1, Math.max(0, audio.volume));
  const begin = performance.now();
  const step = (now: number) => {
    if (generation !== fadeGeneration) return;
    const elapsed = ms <= 0 ? 1 : (now - begin) / ms;
    const ratio = Math.min(1, Math.max(0, elapsed));
    audio.volume = Math.min(1, Math.max(0, start + (goal - start) * ratio));
    if (ratio < 1) {
      requestAnimationFrame(step);
      return;
    }
    done?.();
  };
  requestAnimationFrame(step);
}

function parseLyric(raw: string): Array<{ time: number; text: string }> {
  const lines: Array<{ time: number; text: string }> = [];
  for (const row of raw.split('\n')) {
    const stamps = row.match(/\[(\d{2}):(\d{2})(?:\.(\d{2,3}))?\]/g);
    if (!stamps) continue;
    const text = row.replace(/\[[^\]]+\]/g, '').trim();
    for (const stamp of stamps) {
      const parts = stamp.slice(1, -1).split(/[:.]/);
      const minutes = Number(parts[0]);
      const seconds = Number(parts[1]);
      const fraction = Number((parts[2] ?? '0').padEnd(3, '0'));
      lines.push({ time: minutes * 60 + seconds + fraction / 1000, text });
    }
  }
  return lines.sort((a, b) => a.time - b.time);
}

async function openLyrics(): Promise<void> {
  const track = nowPlaying.value;
  if (!track) return;
  if (router.currentRoute.value.path !== '/') await router.push('/');
  showLyrics.value = true;
  revealControls();
  if (!videoTheme.value) await loadLyrics(track);
}

async function loadLyrics(track: Track): Promise<void> {
  const key =
    track.source === 'qq'
      ? track.mid ?? ''
      : track.source === 'kugou'
        ? track.hash ?? ''
        : track.source === 'qishui'
          ? track.qishuiId ?? ''
          : String(track.id);
  if (lyricTrackId.value === key && lyricLines.value.length > 0) return;
  const raw =
    track.source === 'qq' && track.mid
      ? await fetchQqLyric(track.mid)
      : track.source === 'kugou' && track.hash
        ? await fetchKugouLyric(track.hash)
        : track.source === 'qishui' && track.qishuiId
          ? await qishuiLyric(track.qishuiId)
          : await fetchLyric(track.id);
  const current = nowPlaying.value;
  const same =
    current &&
    (current.source === 'qq'
      ? current.mid === track.mid
      : current.source === 'kugou'
        ? current.hash === track.hash
        : current.source === 'qishui'
          ? current.qishuiId === track.qishuiId
          : current.id === track.id);
  if (!same) return;
  lyricTrackId.value = key;
  lyricLines.value = parseLyric(raw);
  currentTime.value = audio.currentTime;
}

const audioDuration = ref(0);
const climaxStart = ref(0);
let stateTimer: number | undefined;
const chartIds = ref<number[]>([]);
const dailyTracks = ref<Track[]>([]);
const DAILY_ID = -100;
/// 汽水「最近播放」虚拟歌单（车机版把它排在歌单最前面）。
const QISHUI_RECENT_ID = -101;
const playSessionId = ref(
  (() => {
    const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789';
    let value = '';
    for (let i = 0; i < 12; i += 1) value += alphabet[Math.floor(Math.random() * alphabet.length)];
    return value;
  })(),
);

function apiPlayMode(): string {
  if (playMode.value === 'one') return 'single_loop';
  if (playMode.value === 'shuffle') return 'shuffle';
  if (playMode.value === 'order') return 'order';
  return 'list_loop';
}

function reportPlayState(): void {
  const track = nowPlaying.value;
  if (!track || track.source === 'qq') return;
  void submitPlayState(track.id, audio.currentTime || 0, playSessionId.value, apiPlayMode());
}
const lyricsThemeComponent = computed(() => resolveLyricTheme(sceneTheme.value));
const sceneBackgrounds = computed(() => {
  if (!loggedIn.value || !customBackgroundEnabled.value || !customBackgroundApplied.value) return [];
  const sources = customBackground.value?.sources ?? [];
  const index = customBackgroundImage.value;
  return index === null ? sources : sources.slice(index, index + 1);
});
const { source: sceneBackground, effect: sceneBackgroundEffect } = useBackgroundSlideshow(
  sceneBackgrounds, customBackgroundInterval, randomBackgroundTransition, backgroundTransition,
);
const backgroundMedia = ref<HTMLImageElement | HTMLVideoElement>();
const activeBackgroundMedia = computed(() =>
  sceneBackground.value && (backgroundMedia.value?.getAttribute('src') === sceneBackground.value
    || (sceneBackgroundEffect.value && backgroundMedia.value instanceof HTMLImageElement))
    ? backgroundMedia.value : undefined);
watch(loggedIn, connected => {
  if (connected) void loadCustomBackground().catch(() => {});
}, { immediate: true });
watch(sceneBackground, () => {
  if (!sceneBackgroundEffect.value) backgroundMedia.value = undefined;
});
const wakeLock = ref(false);
let sentinel: WakeLockSentinel | null = null;

async function acquireWakeLock(): Promise<void> {
  if (sentinel || !('wakeLock' in navigator)) return;
  try {
    sentinel = await navigator.wakeLock.request('screen');
    wakeLock.value = true;
    sentinel.addEventListener('release', () => {
      sentinel = null;
      wakeLock.value = false;
    });
  } catch {
    wakeLock.value = false;
  }
}

function releaseWakeLock(): void {
  void sentinel?.release();
  sentinel = null;
  wakeLock.value = false;
}
const analyserNode = ref<AnalyserNode | null>(null);
let audioCtx: AudioContext | null = null;

function ensureAudioGraph(): void {
  if (audioCtx) {
    void audioCtx.resume();
    return;
  }
  try {
    audioCtx = new AudioContext();
    const source = audioCtx.createMediaElementSource(audio);
    const analyser = audioCtx.createAnalyser();
    analyser.fftSize = 512;
    analyser.smoothingTimeConstant = 0.72;
    analyser.minDecibels = -90;
    analyser.maxDecibels = -15;
    source.connect(analyser);
    analyser.connect(audioCtx.destination);
    analyserNode.value = analyser;
  } catch {
    audioCtx = null;
  }
}
function seekTo(time: number): void {
  if (!audio.src) return;
  audio.currentTime = time;
  currentTime.value = time;
}

function persistLast(): void {
  const track = nowPlaying.value;
  if (!track) return;
  localStorage.setItem(
    'modo.last',
    JSON.stringify({
      track,
      pos: audio.currentTime || 0,
      playlistId: selectedPlaylist.value.id,
      queue: playbackQueue.value,
    }),
  );
}

async function restoreLast(): Promise<void> {
  const raw = localStorage.getItem('modo.last');
  if (!raw) return;
  try {
    const saved = JSON.parse(raw) as {
      track?: Track;
      pos?: number;
      playlistId?: number;
      queue?: Track[];
    };
    if (!saved?.track) return;
    nowPlaying.value = saved.track;
    playbackQueue.value = saved.queue?.length ? saved.queue : [saved.track];
    if (saved.queue && saved.queue.length > 0) {
      tracks.value = saved.queue;
      const index = saved.queue.findIndex(item => trackKey(item) === trackKey(saved.track!));
      activeTrack.value = index >= 0 ? index : 0;
      mode.value = 'songs';
      loadImages(saved.queue);
    }
    void loadImage(saved.track.cover);
    const url = saved.track.source === 'kugou' ? await kugouTrackUrl(saved.track)
      : saved.track.source === 'qq' && saved.track.mid ? await qqMusicUrl(saved.track.mid, qualityIdFor('qq'))
      : await fetchSongUrl(saved.track.id, playQuality.value.br, playQuality.value.level);
    if (!url) return;
    audio.src = url;
    resumeAt = saved.pos || 0;
  } catch {
    localStorage.removeItem('modo.last');
  }
}

function closeLyrics(): void {
  showLyrics.value = false;
  sceneSettingsOpen.value = false;
  lyricStylesOpen.value = false;
  orbitAnchorsOpen.value = false;
  immersive.value = false;
  revealControls();
}

watch(volume, (value) => {
  audio.volume = value;
  localStorage.setItem('modo.volume', String(value));
});

watch(fadeIn, (value) => localStorage.setItem('modo.fadein', String(value)));
watch(fadeOut, (value) => localStorage.setItem('modo.fadeout', String(value)));

function kugouTrackUrl(track: Track, level = qualityIdFor('kugou')): Promise<string> {
  return track.hash ? kugouUrl(track.hash, track.albumId ?? 0, track.albumAudioId ?? 0, level) : Promise.resolve('');
}

async function play(track: Track, queue = tracks.value): Promise<void> {
  if (!track || track.id < 0) return;
  restoreVolume();
  playbackQueue.value = queue.some(item => trackKey(item) === trackKey(track)) ? [...queue] : [track];
  const browsingIndex = tracks.value.findIndex(item => trackKey(item) === trackKey(track));
  if (browsingIndex >= 0) activeTrack.value = browsingIndex;
  if (track.source === 'qishui') {
    const remote = track.qishuiId ? await qishuiUrl(track.qishuiId) : '';
    const url = remote ? (await qishuiAudio(remote)) || remote : '';
    if (!url) {
      skipUnplayable(track, `《${track.name}》没有可用播放地址，已自动跳过`);
      return;
    }
    climaxStart.value = 0;
    failedTracks.clear();
      ensureAudioGraph();
    pendingTrack = track;
    audio.src = url;
    try {
      await audio.play();
    } catch {
      if (pendingTrack !== track) return;
      pendingTrack = null;
      skipUnplayable(track, `《${track.name}》无法播放，已自动跳过`);
      return;
    }
    pendingTrack = null;
    nowPlaying.value = track;
    void loadImage(track.cover);
    return;
  }
  if (track.source === 'kugou') {
    const level = qualityIdFor('kugou');
    const url = await kugouTrackUrl(track, level);
    if (!url) {
      showToast('播放失败', '酷狗音乐 没有可用播放地址');
      return;
    }
    climaxStart.value = track.hash ? await kugouClimax(track.hash) : 0;
    failedTracks.clear();
      ensureAudioGraph();
    pendingTrack = track;
    audio.src = url;
    try {
      await audio.play();
    } catch {
      if (pendingTrack !== track) return;
      const fallback = level !== '128' ? await kugouTrackUrl(track, '128') : '';
      if (pendingTrack !== track) return;
      if (fallback && fallback !== url) {
        audio.src = fallback;
        await audio.play().catch(() => {});
        if (pendingTrack !== track) return;
      }
      if (audio.paused || audio.error) {
        pendingTrack = null;
        showToast('播放失败', '酷狗音乐 无法播放该音频');
        return;
      }
      showToast('已回退到标准音质', '当前设备无法播放所选酷狗音频。');
    }
    pendingTrack = null;
    nowPlaying.value = track;
    void loadImage(track.cover);
    return;
  }
  climaxStart.value = 0;
  const qqQuality = qualityIdFor('qq');
  const url = track.source === 'qq' && track.mid
    ? qqQuality === 'ape'
      ? (await qqMusicApe(track.mid)) ||
        (await qqMusicUrl(track.mid, 'flac')) ||
        (await qqMusicUrl(track.mid, '320'))
      : await qqMusicUrl(track.mid, qqQuality)
    : await fetchSongUrl(track.id, playQuality.value.br, playQuality.value.level);
  if (!url) {
    skipUnplayable(track, `《${track.name}》没有可用播放地址，已自动跳过`);
    return;
  }
  failedTracks.clear();
  ensureAudioGraph();
  pendingTrack = track;
  audio.src = url;
  try {
    await audio.play();
  } catch {
    pendingTrack = null;
    skipUnplayable(track, `《${track.name}》无法播放，已自动跳过`);
    return;
  }
  pendingTrack = null;
  nowPlaying.value = track;
  void loadImage(track.cover);
}

function skipUnplayable(track: Track, message: string): void {
  const key = trackKey(track);
  if (failedTracks.has(key)) return;
  failedTracks.add(key);
  skippedStreak += 1;
  showToast('播放失败', message);
  if (skippedStreak >= 5) {
    skippedStreak = 0;
    audio.pause();
    playing.value = false;
    showToast('已暂停', '连续 5 首无法播放，已停止自动跳过');
    return;
  }
  const queue = playbackQueue.value;
  if (queue.length > 1 && failedTracks.size < queue.length) {
    const index = queue.findIndex((item) => trackKey(item) === key);
    for (let step = 1; step <= queue.length; step += 1) {
      const next = queue[(index + step) % queue.length];
      if (!failedTracks.has(trackKey(next))) {
        void play(next, queue);
        return;
      }
    }
  }
  showToast('无法播放', '队列中没有其他可播放的歌曲');
}

function seekRatio(ratio: number): void {
  if (!audio.duration) return;
  audio.currentTime = ratio * audio.duration;
}

type NativeMediaWindow = Window & { ModoSystemMedia?: { postMessage: (state: string) => void } };
function syncSystemMedia(): void {
  const track = nowPlaying.value;
  (window as NativeMediaWindow).ModoSystemMedia?.postMessage(JSON.stringify({
    active: !!track, title: track?.name ?? '', artist: track?.artist ?? '', cover: track?.cover ?? '',
    playing: playing.value, position: currentTime.value, duration: audioDuration.value, rate: playbackRate.value,
  }));
}
function systemMediaAction(event: Event): void {
  const { action, position } = (event as CustomEvent<{ action: string; position: number }>).detail;
  if (action === 'play') {
    fadeGeneration++;
    if (!audio.src) { toggle(); return; }
    ensureAudioGraph();
    audio.volume = Math.min(1, Math.max(0, volume.value));
    void audio.play().then(syncSystemMedia).catch(error => console.warn('[SystemMedia] Play failed', error));
  } else if (action === 'pause') {
    fadeGeneration++;
    audio.pause();
    syncSystemMedia();
  }
  else if (action === 'nexttrack') move(1);
  else if (action === 'previoustrack') move(-1);
  else if (action === 'seekto' && Number.isFinite(position)) seekTo(Math.max(0, Math.min(audio.duration || 0, position / 1000)));
}
watch([playing, nowPlaying, () => Math.floor(currentTime.value), audioDuration, playbackRate], syncSystemMedia);
onMounted(() => {
  window.addEventListener('modo-system-media', systemMediaAction);
  window.addEventListener('modo-system-media-sync', syncSystemMedia);
  syncSystemMedia();
});
onBeforeUnmount(() => {
  window.removeEventListener('modo-system-media', systemMediaAction);
  window.removeEventListener('modo-system-media-sync', syncSystemMedia);
  (window as NativeMediaWindow).ModoSystemMedia?.postMessage(JSON.stringify({ active: false }));
});
const mediaSession = navigator.mediaSession;
const mediaActions: Partial<Record<MediaSessionAction, MediaSessionActionHandler>> = {
  play: () => { if (audio.paused) toggle(); },
  pause: () => { if (!audio.paused) toggle(); },
  previoustrack: () => move(-1),
  nexttrack: () => move(1),
  seekto: (details) => {
    if (details.seekTime !== undefined && Number.isFinite(audio.duration)) {
      seekTo(Math.min(audio.duration, Math.max(0, details.seekTime)));
    }
  },
};

watch(nowPlaying, (track) => {
  if ((window as NativeMediaWindow).ModoSystemMedia || !mediaSession || typeof MediaMetadata !== 'function') return;
  mediaSession.metadata = track ? new MediaMetadata({
    title: track.name,
    artist: track.artist,
    artwork: track.cover ? [{ src: track.cover }] : [],
  }) : null;
});

watch([playing, nowPlaying, currentTime, audioDuration, playbackRate], ([isPlaying, track, time, duration, rate]) => {
  if ((window as NativeMediaWindow).ModoSystemMedia || !mediaSession) return;
  mediaSession.playbackState = track ? (isPlaying ? 'playing' : 'paused') : 'none';
  if (typeof mediaSession.setPositionState === 'function' && Number.isFinite(duration) && duration > 0) {
    mediaSession.setPositionState({ duration, playbackRate: rate, position: Math.max(0, Math.min(duration, time)) });
  }
});

onMounted(() => {
  if (!mediaSession) return;
  for (const [action, handler] of Object.entries(mediaActions)) {
    try { mediaSession.setActionHandler(action as MediaSessionAction, handler); } catch { /* Optional actions vary by WebView. */ }
  }
});

onBeforeUnmount(() => {
  if (!mediaSession) return;
  for (const action of Object.keys(mediaActions)) {
    try { mediaSession.setActionHandler(action as MediaSessionAction, null); } catch { /* Optional actions vary by WebView. */ }
  }
  mediaSession.metadata = null;
});

function toggle(): void {
  if (!audio.src) {
    if (nowPlaying.value && playbackQueue.value.length) {
      void play(nowPlaying.value, playbackQueue.value);
      return;
    }
    if (mode.value === 'search') {
      const track = selectedSearchItem.value?.track;
      if (track) void play(track, searchItems.value.flatMap(item => item.track ? [item.track] : []));
      return;
    }
    const track = selectedTrack.value;
    if (track) void play(track);
    return;
  }
  ensureAudioGraph();
  if (audio.paused) {
    const target = Math.min(1, Math.max(0, volume.value));
    audio.volume = 0;
    void audio.play().catch(() => { });
    fadeToValue(target, fadeIn.value * 1000);
    return;
  }
  fadeToValue(0, fadeOut.value * 1000, () => {
    audio.pause();
  });
}

const glowRgb = computed<[number, number, number] | null>(() => {
  if (!glow.value) return null;
  const hex = glow.value.replace('#', '');
  if (hex.length < 6) return null;
  return [parseInt(hex.slice(0, 2), 16), parseInt(hex.slice(2, 4), 16), parseInt(hex.slice(4, 6), 16)];
});

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const red = r / 255;
  const green = g / 255;
  const blue = b / 255;
  const max = Math.max(red, green, blue);
  const min = Math.min(red, green, blue);
  const lightness = (max + min) / 2;
  if (max === min) return [0, 0, lightness * 100];
  const delta = max - min;
  const saturation = lightness > 0.5 ? delta / (2 - max - min) : delta / (max + min);
  let hue = 0;
  if (max === red) hue = ((green - blue) / delta + (green < blue ? 6 : 0)) / 6;
  else if (max === green) hue = ((blue - red) / delta + 2) / 6;
  else hue = ((red - green) / delta + 4) / 6;
  return [hue * 360, saturation * 100, lightness * 100];
}

const themeStops = computed<string[]>(() => {
  const color = glowRgb.value;
  if (!color) return ['#e6e6ec', '#b9c7ff', '#f4a3c8'];
  const [h, s, l] = rgbToHsl(color[0], color[1], color[2]);
  const sat = Math.max(55, Math.min(95, s));
  const light = Math.max(52, Math.min(68, l));
  return [
    'hsl(' + Math.round((h + 340) % 360) + ', ' + sat + '%, ' + light + '%)',
    'hsl(' + Math.round(h) + ', ' + sat + '%, ' + light + '%)',
    'hsl(' + Math.round((h + 40) % 360) + ', ' + sat + '%, ' + Math.round(light * 0.92) + '%)',
  ];
});

async function loadImage(url: string, size = 400): Promise<void> {
  const src = sized(url, size);
  if (!src) return;
  const cached = cache.get(src);
  if (cached) {
    images[url] = cached;
    return;
  }
  if (images[url] || pending.has(src)) return;
  pending.add(src);
  try {
    const data = await fetchImageData(src);
    if (!data) {
      unavailableArtwork.add(url);
      return;
    }
    unavailableArtwork.delete(url);
    cache.set(src, data);
    images[url] = data;
    const color = await averageColor(data);
    if (color) {
      colorCache.set(url, color);
      if (selectedCover.value === url) glow.value = color;
    }
  } catch {
    if (!images[url]) unavailableArtwork.add(url);
  } finally {
    pending.delete(src);
  }
}

function loadAround(index: number, list: Array<{ cover: string }> = items.value): void {
  for (let offset = -2; offset <= 2; offset += 1) {
    const item = list[index + offset];
    if (item) void loadImage(item.cover);
  }
}

async function fillRemaining(list: Array<{ cover: string }>): Promise<void> {
  for (const item of list) {
    if (item.cover && !images[item.cover]) await loadImage(item.cover);
  }
}

function loadImages(list: Array<{ cover: string }>): void {
  loadAround(active.value, list);
  void fillRemaining(list);
}

function popEnter(el: Element, done: () => void): void {
  const animation = el.animate(
    [
      { opacity: 0, translate: '0 6px' },
      { opacity: 1, translate: '0 0' },
    ],
    { duration: 150, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' },
  );
  animation.onfinish = () => done();
}

function popLeave(el: Element, done: () => void): void {
  const animation = el.animate(
    [
      { opacity: 1, translate: '0 0' },
      { opacity: 0, translate: '0 4px' },
    ],
    { duration: 110, easing: 'ease-in' },
  );
  animation.onfinish = () => done();
}

function clearLibrary(): void {
  likedReady.value = false;
  likedCache.value = [];
  playlists.value = [];
  tracks.value = [];
  dailyTracks.value = [];
  chartIds.value = [];
  activePlaylist.value = 0;
  activeTrack.value = 0;
  mode.value = 'playlists';
}

let platformToken = 0;
const refreshingLibrary = ref(false);
const libraryLoad = ref<{ platform: string; confirmed: boolean; phase: 'loading' | 'error' }>();
const libraryPhase = computed(() => {
  const load = libraryLoad.value;
  return load?.platform === activePlatform.value && (load.confirmed || loggedIn.value) ? load.phase : undefined;
});
let libraryLoadToken = 0;

function updateLibraryPlaylists(items: Playlist[], preserveSelection: boolean): void {
  const selectedId = selectedPlaylist.value.id;
  playlists.value = items;
  const index = preserveSelection ? items.findIndex(item => item.id === selectedId) : -1;
  activePlaylist.value = Math.max(0, index);
  if (preserveSelection && index < 0 && mode.value === 'songs' && !searchReturn.value) {
    mode.value = 'playlists';
  }
}

async function loadNetease(refresh = false): Promise<void> {
  const token = ++platformToken;
  const session = await fetchSessionOrNull();
  if (token !== platformToken || activePlatform.value !== 'netease') return;
  if (!session) {
    if (refresh) throw new Error('无法获取网易云登录状态');
    return;
  }
  neteaseSession.value = session;
  if (!session.loggedIn || !session.userId) {
    clearLibrary();
    return;
  }
  const [owned, charts, daily] = await Promise.all([
    refresh ? invoke<Playlist[]>('user_playlists', { uid: session.userId }) : fetchPlaylists(session.userId),
    fetchToplist(),
    fetchDailyRecommend(),
  ]);
  if (token !== platformToken || activePlatform.value !== 'netease') return;
  dailyTracks.value = daily;
  chartIds.value = charts.map((item) => item.id);
  const dailyPlaylist: Playlist[] = daily.length
    ? [{ id: DAILY_ID, name: '每日推荐', cover: daily[0]?.cover ?? '', count: daily.length }]
    : [];
  // 「我喜欢的音乐」：取一次缓存，用第一首封面做缩略图（与汽水「最近播放」同做法）。
  let liked: Track[] = [];
  let ready = false;
  try {
    liked = await fetchLikedTracks(session.userId);
    ready = true;
  } catch (error) {
    // 失败必须说出来：静默吞掉会表现为「所有心都不亮」。
    showToast('我喜欢的音乐载入失败', String(error));
  }
  if (token !== platformToken || activePlatform.value !== 'netease') return;
  likedCache.value = liked;
  likedReady.value = ready;
  // 不能只依赖服务端的 specialType=5：字段类型变动时它会被读成 0，
  // 「我喜欢的音乐」整条就从列表里消失了。缓存取到了就自己补一条。
  const likedEntry: Playlist[] = ready && !owned.some(item => item.liked) ? [likedPlaylist(liked)] : [];
  updateLibraryPlaylists([...dailyPlaylist, ...likedEntry, ...owned.map(item => ready && item.liked ? likedPlaylist(liked, item) : item), ...charts], refresh);
  loadImages(playlists.value);
}

async function refreshQqProfile(): Promise<void> {
  if (!qqSession.value.loggedIn) return;
  const profile = await qqMusicProfile();
  if (!profile) return;
  qqSession.value = {
    ...qqSession.value,
    nickname: profile.nickname || qqSession.value.nickname,
    avatar: profile.avatar,
    vipType: profile.vipType,
  };
}

async function syncPlatform(): Promise<void> {
  const session = await fetchSessionOrNull();
  if (!session) {
    if (activePlatform.value === 'qq') await loadQq();
    if (activePlatform.value === 'kugou') await loadKugou();
    if (activePlatform.value === 'qishui') await loadQishui();
    return;
  }
  const wasLoggedIn = neteaseSession.value.loggedIn;
  const wasQq = qqSession.value.loggedIn;
  const qq = await qqLoginStatusOrNull();
  if (!qq) return;
  qqSession.value = qq;
  if (qq.loggedIn) await refreshQqProfile();

  const storedPlatform = localStorage.getItem('modo.platform') ?? '';
  if (storedPlatform && storedPlatform !== activePlatform.value &&
    platforms.some((item) => item.id === storedPlatform)) {
    activePlatform.value = storedPlatform;
    clearLibrary();
    if (storedPlatform === 'netease') await loadNetease();
    if (storedPlatform === 'qq') await loadQq();
    if (storedPlatform === 'kugou') await loadKugou();
    if (storedPlatform === 'qishui') await loadQishui();
    return;
  }

  if (activePlatform.value === 'kugou') {
    neteaseSession.value = session;
    const status = await kugouLoginStatus();
    if (status.loggedIn !== kugouSession.value.loggedIn || playlists.value.length === 0) {
      await loadKugou();
    } else {
      kugouSession.value = status;
    }
    return;
  }

  if (activePlatform.value === 'qishui') {
    neteaseSession.value = session;
    const status = await qishuiStatus();
    if (status.loggedIn !== qishuiSession.value.loggedIn || playlists.value.length === 0) {
      await loadQishui();
    } else {
      qishuiSession.value = status;
    }
    return;
  }

  if (activePlatform.value === 'qq') {
    neteaseSession.value = session;
    if (qqSession.value.loggedIn !== wasQq || playlists.value.length === 0) await loadQq();
    return;
  }
  if (activePlatform.value === 'netease') {
    if (session.loggedIn !== wasLoggedIn || session.userId !== neteaseSession.value.userId) {
      await loadNetease();
    } else {
      neteaseSession.value = session;
    }
    return;
  }
  neteaseSession.value = session;
}

async function loadQq(refresh = false): Promise<void> {
  const token = ++platformToken;
  const qq = await qqLoginStatusOrNull();
  if (token !== platformToken || activePlatform.value !== 'qq') return;
  if (!qq) {
    if (refresh) throw new Error('无法获取 QQ 音乐登录状态');
    return;
  }
  qqSession.value = qq;
  if (qqSession.value.loggedIn) await refreshQqProfile();
  if (token !== platformToken || activePlatform.value !== 'qq') return;
  if (!refresh || !qq.loggedIn) clearLibrary();
  if (!qqSession.value.loggedIn) return;
  const catalog = refresh
    ? (await invoke<{ playlists: Playlist[] }>('qq_music_catalog')).playlists
    : await qqMusicCatalog();
  if (token !== platformToken || activePlatform.value !== 'qq') return;
  const liked = refresh ? playlists.value.find(item => item.liked) : undefined;
  updateLibraryPlaylists(liked ? [liked, ...catalog] : catalog, refresh);
  chartIds.value = catalog.map((item) => item.id);
  try {
    const liked = await invoke<Track[]>('qq_liked_tracks');
    if (token !== platformToken || activePlatform.value !== 'qq') return;
    syncLikedPlaylist(liked.map(track => ({ ...track, id: 0, source: 'qq' })));
    likedReady.value = true;
  } catch (error) {
    if (token === platformToken) showToast('QQ 音乐喜欢的歌曲载入失败', String(error));
  }
  loadImages(catalog);
}

async function loadQishui(refresh = false): Promise<void> {
  const token = ++platformToken;
  const session = await qishuiStatus();
  if (token !== platformToken || activePlatform.value !== 'qishui') return;
  qishuiSession.value = session;
  if (!qishuiSession.value.loggedIn) {
    clearLibrary();
    return;
  }
  // 账号歌单由后端按当前登录方式选择接口。
  let playlists_: Playlist[] = [];
  let failure = '';
  try {
    playlists_ = await qishuiMyPlaylists();
  } catch (error) {
    failure = String(error);
  }
  // TEMP 诊断：把前端真正拿到的值暴露出来（确认后删除）
  (window as Window & { __modoQishui?: unknown }).__modoQishui = {
    got: playlists_,
    gotIsArray: Array.isArray(playlists_),
    gotLength: (playlists_ as unknown as { length?: number })?.length,
    gotKeys: playlists_ && typeof playlists_ === 'object' && !Array.isArray(playlists_)
      ? Object.keys(playlists_)
      : null,
    failure,
  };
  if (token !== platformToken || activePlatform.value !== 'qishui') return;
  if (!playlists_.length && session.loginMode !== 'pc') {
    try {
      const fallback = await qishuiCatalog();
      if (token !== platformToken || activePlatform.value !== 'qishui') return;
      playlists_ = fallback;
    } catch (error) {
      // 兜底也失败时，把真正的失败原因留下，别只说「为空」。
      failure = failure || String(error);
    }
  }
  if (!playlists_.length) {
    // 请求成功但两条链路都没有内容，才叫空。
    if (failure && refresh) throw new Error(failure);
    if (failure) showToast('汽水 歌单载入失败', failure);
    else showToast('提示', '汽水 暂无歌单');
    return;
  }
  // 车机版把「最近播放」排在歌单最前面，这里用虚拟歌单补上同一个位置。
  // 先在外面取一次，用第一首的封面做条目缩略图，点进去就不用再请求了。
  let recent: Track[] = [];
  try {
    recent = await qishuiRecentPlayed();
  } catch {
    // 车机凭证缺失或过期时静默降级，歌单照常显示。
  }
  if (token !== platformToken || activePlatform.value !== 'qishui') return;
  playlists_ = await Promise.all(playlists_.map(async playlist => {
    if (!/喜欢的音乐|在抖音收藏的音乐/.test(playlist.name) || !playlist.qishuiId) return playlist;
    if (playlist.cover) {
      await loadImage(playlist.cover);
      if (images[playlist.cover]) return playlist;
    }
    const tracks = await qishuiTracks(playlist.qishuiId, playlist.ownerId, playlist.kind);
    const trackCover = tracks.find(track => track.cover)?.cover;
    if (trackCover) {
      await loadImage(trackCover);
      if (images[trackCover]) return { ...playlist, cover: trackCover };
    }
    const placeholder = import.meta.env.BASE_URL + 'qishui.png';
    images[placeholder] = placeholder;
    return { ...playlist, cover: placeholder };
  }));
  if (token !== platformToken || activePlatform.value !== 'qishui') return;
  qishuiRecentCache.value = recent;
  playlists_ = [{
    id: QISHUI_RECENT_ID,
    name: '最近播放',
    cover: recent[0]?.cover ?? '',
    count: recent.length,
  }, ...playlists_];
  updateLibraryPlaylists(playlists_, refresh);
  loadImages(playlists_);
}

async function loadKugou(refresh = false): Promise<void> {
  const token = ++platformToken;
  const session = await kugouLoginStatus();
  if (token !== platformToken || activePlatform.value !== 'kugou') return;
  kugouSession.value = session;
  if (!refresh || !session.loggedIn) clearLibrary();
  if (!kugouSession.value.loggedIn) return;
  const [owned, ranks, dailyTracks] = await Promise.all([
    refresh
      ? invoke<{ playlists: Playlist[] }>('kugou_user_playlists', { page: 1 }).then(data => data.playlists)
      : kugouUserPlaylists(),
    kugouRankCatalog(),
    kugouDaily(),
  ]);
  if (token !== platformToken || activePlatform.value !== 'kugou') return;
  kugouDailyCache.value = dailyTracks;
  const daily = {
    id: -300,
    name: '每日推荐',
    cover: dailyTracks[0]?.cover ?? '',
    count: dailyTracks.length,
  };
  const catalog = [daily, ...owned, ...ranks];
  const liked = refresh ? playlists.value.find(item => item.liked) : undefined;
  if (liked && !catalog.some(item => item.id === liked.id)) catalog.push(liked);
  updateLibraryPlaylists(catalog, refresh);
  chartIds.value = ranks.map((item) => item.id);
  loadImages(catalog);
  try {
    const result = await invoke<{ playlist: Playlist; tracks: Track[] }>('kugou_liked_tracks');
    if (token !== platformToken || activePlatform.value !== 'kugou') return;
    if (!playlists.value.some(item => item.id === result.playlist.id)) {
      playlists.value = [...playlists.value, result.playlist];
    }
    syncLikedPlaylist(result.tracks.map(song => ({ ...song, source: 'kugou' })));
    likedReady.value = true;
  } catch (error) {
    if (token === platformToken) showToast('酷狗我喜欢载入失败', String(error));
  }
}

async function loadPlatformLibrary(confirmed = false): Promise<void> {
  const platform = activePlatform.value;
  const token = ++libraryLoadToken;
  libraryLoad.value = { platform, confirmed, phase: 'loading' };
  try {
    if (platform === 'netease') await loadNetease(confirmed);
    else if (platform === 'qq') await loadQq(confirmed);
    else if (platform === 'kugou') await loadKugou(confirmed);
    else if (platform === 'qishui') await loadQishui(confirmed);
    if (token !== libraryLoadToken || platform !== activePlatform.value) return;
    libraryLoad.value = confirmed && !loggedIn.value ? { platform, confirmed, phase: 'error' } : undefined;
  } catch (error) {
    if (token !== libraryLoadToken || platform !== activePlatform.value) return;
    libraryLoad.value = { platform, confirmed, phase: 'error' };
    if (!confirmed && !loggedIn.value) showToast('载入失败', String(error));
  }
}

async function refreshLibrary(): Promise<void> {
  if (refreshingLibrary.value || libraryPhase.value === 'loading') return;
  const platform = activePlatform.value;
  refreshingLibrary.value = true;
  try {
    if (platform === 'netease') await loadNetease(true);
    if (platform === 'qq') await loadQq(true);
    if (platform === 'kugou') await loadKugou(true);
    if (platform === 'qishui') await loadQishui(true);
  } catch (error) {
    if (platform === activePlatform.value) showToast('刷新同步失败', String(error));
  } finally {
    refreshingLibrary.value = false;
  }
}

async function choosePlatform(id: string): Promise<void> {
  menuOpen.value = false;
  if (id === activePlatform.value) return;
  platformToken += 1;
  activePlatform.value = id;
  clearLibrary();
  await loadPlatformLibrary();
}

/** Swiping the guest screen moves to the next/previous usable platform. */
function switchGuestPlatform(direction: 1 | -1): void {
  const usable = platforms.filter((item) => !unavailable(item));
  if (usable.length < 2) return;
  const index = usable.findIndex((item) => item.id === activePlatform.value);
  const next = usable[((index < 0 ? 0 : index) + direction + usable.length) % usable.length];
  if (!next || next.id === activePlatform.value) return;
  void choosePlatform(next.id);
}

function chooseQuality(id: string): void {
  setQualityFor(activePlatform.value, id);
}

function openLogin(): void {
  if (loggedIn.value) return;
  void router.push({ path: '/platform', query: { from: 'home', platform: activePlatform.value } });
}

async function signOut(): Promise<void> {
  if (refreshingLibrary.value) return;
  libraryLoadToken++;
  platformToken++;
  libraryLoad.value = undefined;
  if (activePlatform.value === 'netease') {
    await logout();
  } else if (activePlatform.value === 'qq') {
    await qqLogout();
  } else if (activePlatform.value === 'kugou') {
    await kugouLogout();
  } else if (activePlatform.value === 'qishui') {
    await qishuiLogout();
  } else {
    return;
  }
  clearLibrary();
  if (activePlatform.value === 'kugou') {
    await loadKugou();
    return;
  }
  if (activePlatform.value === 'qishui') {
    await loadQishui();
    return;
  }
  await syncPlatform();
}

function move(step: number): void {
  if (nowPlaying.value && playbackQueue.value.length) {
    const queue = playbackQueue.value;
    if (playMode.value === 'one') {
      audio.currentTime = 0;
      void audio.play().catch(() => { });
      return;
    }
    const current = queue.findIndex(item => trackKey(item) === trackKey(nowPlaying.value!));
    const jump = playMode.value === 'shuffle' && queue.length > 1
      ? (step < 0 ? -1 : 1) * (1 + Math.floor(Math.random() * (queue.length - 1)))
      : step;
    const next = queue[((current + jump) % queue.length + queue.length) % queue.length];
    if (next) void play(next, queue);
    return;
  }
  if (mode.value === 'search') {
    browse(step);
    return;
  }
  if (mode.value === 'songs') {
    const next = activeTrack.value + step;
    if (next < 0 || next >= tracks.value.length) return;
    activeTrack.value = next;
    const track = tracks.value[next];
    if (track && audio.src) void play(track);
    return;
  }
  const next = activePlaylist.value + step;
  if (next < 0 || next >= playlistItems.value.length) return;
  activePlaylist.value = next;
}

function browse(step: number): void {
  if (mode.value === 'search') {
    const next = searchIndex.value + step;
    if (next >= 0 && next < searchItems.value.length) searchIndex.value = next;
    return;
  }
  if (mode.value === 'songs') {
    const next = activeTrack.value + step;
    if (next < 0 || next >= tracks.value.length) return;
    activeTrack.value = next;
    return;
  }
  const next = activePlaylist.value + step;
  if (next < 0 || next >= playlistItems.value.length) return;
  activePlaylist.value = next;
}

async function openPlaylist(): Promise<true | void> {
  const playlist = selectedPlaylist.value;
  failedTracks.clear();
  // 网易云「我喜欢的音乐」虚拟歌单：用加载时取好的缓存，不再重复请求。
  if (playlist.liked && likedReady.value) {
    const songs = likedCache.value;
    if (!songs.length) {
      showToast('提示', '我喜欢的音乐为空');
      return;
    }
    tracks.value = songs;
    activeTrack.value = 0;
    mode.value = 'songs';
    loadImages(tracks.value);
    return true;
  }
  if (activePlatform.value === 'qq') {
    const songs = await qqMusicTracks(playlist.id, Boolean(playlist.chart));
    if (!songs.length) {
      showToast('提示', 'QQ音乐 歌曲列表为空');
      return;
    }
    tracks.value = songs.map((song) => ({
      id: 0,
      name: song.name,
      artist: song.artist,
      cover: song.cover,
      mid: song.mid,
      source: 'qq' as const,
    }));
    activeTrack.value = 0;
    mode.value = 'songs';
    loadImages(tracks.value);
    return true;
  }
  if (activePlatform.value === 'qishui') {
    // 虚拟「最近播放」：走车机开放接口，需要车机登录凭证。
    if (playlist.id === QISHUI_RECENT_ID) {
      // 侧边栏加载时已经取过一次，直接用缓存，不再重复请求。
      let songs = qishuiRecentCache.value;
      if (!songs.length) {
        try {
          songs = await qishuiRecentPlayed();
          qishuiRecentCache.value = songs;
        } catch (error) {
          showToast('汽水 最近播放不可用', String(error));
          return;
        }
      }
      if (!songs.length) {
        showToast('提示', '汽水 最近播放为空');
        return;
      }
      tracks.value = songs;
      activeTrack.value = 0;
      mode.value = 'songs';
      loadImages(tracks.value);
      return true;
    }
    if (!playlist.qishuiId) {
      if (!qishuiSession.value.loggedIn) showToast('提示', '汽水 尚未登录，请先到平台连接里登录');
      else if (playlist.id === -1) showToast('提示', '汽水 暂无歌单');
      else showToast('提示', '汽水 歌单不可用');
      return;
    }
    const songs = await qishuiTracks(playlist.qishuiId, playlist.ownerId, playlist.kind);
    if (!songs.length) {
      showToast('提示', '汽水 歌单为空');
      return;
    }
    tracks.value = songs;
    activeTrack.value = 0;
    mode.value = 'songs';
    loadImages(tracks.value);
    return true;
  }
  if (activePlatform.value === 'kugou') {
    if (playlist.id === -300) {
      const songs =
        kugouDailyCache.value.length > 0 ? kugouDailyCache.value : await kugouDaily();
      if (!songs.length) {
        showToast('提示', '酷狗音乐 每日推荐为空');
        return;
      }
      tracks.value = songs;
      activeTrack.value = 0;
      mode.value = 'songs';
      loadImages(tracks.value);
      return true;
    }
    if (!playlist.rankCid) {
      const songs = await kugouPlaylistTracks(playlist.id);
      if (!songs.length) {
        showToast('提示', '酷狗音乐 歌单为空');
        return;
      }
      tracks.value = songs;
      activeTrack.value = 0;
      mode.value = 'songs';
      loadImages(tracks.value);
      return true;
    }
    const songs = await kugouRankTracks(playlist.id, playlist.rankCid);
    if (!songs.length) {
      showToast('提示', '酷狗音乐 榜单为空');
      return;
    }
    tracks.value = songs;
    activeTrack.value = 0;
    mode.value = 'songs';
    loadImages(tracks.value);
    return true;
  }
  if (playlist.id === DAILY_ID) {
    if (dailyTracks.value.length === 0) {
      dailyTracks.value = await fetchDailyRecommend();
    }
    if (dailyTracks.value.length === 0) {
      showToast('提示', '无音乐');
      return;
    }
      tracks.value = dailyTracks.value;
    activeTrack.value = 0;
    mode.value = 'songs';
    loadImages(tracks.value);
    return true;
  }
  if (playlist.id < 0) {
    openLogin();
    return;
  }
  const list = await fetchTracks(playlist.id);
  if (list.length === 0) {
    showToast('提示', '无音乐');
    return;
  }
  tracks.value = list;
  activeTrack.value = 0;
  mode.value = 'songs';
  loadImages(list);
  return true;
}

/// 侧栏「我喜欢」落在首页的虚拟歌单上：复用登录时取好的缓存（liked_tracks），
/// 播放队列、红心按钮和音质选择都在这个组件里，所以不另开页面。
let likedPending = false;

async function openLikedFromRoute(): Promise<void> {
  if (route.query.panel !== 'liked') return;
  const index = playlistItems.value.findIndex((item) => item.liked);
  if (index < 0) {
    if (!neteaseSession.value.loggedIn) {
      showToast('提示', '请先在平台连接里登录网易云音乐');
      void router.replace({ path: '/', query: {} });
      return;
    }
    if (likedReady.value) {
      // 服务端没给 specialType，列表里就没有这条虚拟歌单：退回用缓存直接开列表。
      if (!likedCache.value.length) {
        showToast('提示', '网易云返回的「我喜欢的音乐」是空的');
      } else {
        tracks.value = likedCache.value;
        activeTrack.value = 0;
        mode.value = 'songs';
        loadImages(tracks.value);
      }
      void router.replace({ path: '/', query: {} });
      return;
    }
    // 刚启动时歌单还在路上：挂起，等列表到了再自动接上，不要先报「没有数据」。
    likedPending = true;
    return;
  }
  likedPending = false;
  activePlaylist.value = index;
  await nextTick();
  await openPlaylist();
  void router.replace({ path: '/', query: {} });
}

watch(() => route.query.panel, (panel) => {
  if (panel === 'liked') void openLikedFromRoute();
}, { immediate: true });

watch(() => playlistItems.value.length, () => {
  if (likedPending) void openLikedFromRoute();
});

function backToPlaylists(): void {
  if (showLyrics.value) {
    closeLyrics();
    return;
  }
  if (mode.value === 'songs' && searchReturn.value) {
    mode.value = 'search';
    searchReturn.value = false;
      loadAround(searchIndex.value, searchItems.value);
    return;
  }
  searchReturn.value = false;
  mode.value = 'playlists';
  void loadImage(selectedPlaylist.value.cover);
}

const coverStage = ref<HTMLElement>();
const coverCanvas = ref<InstanceType<typeof CoverCanvas>>();
const returnPosition = shallowRef<ReturnType<InstanceType<typeof CoverCanvas>['position']>>();
const cardTiltDuration = 220;
const cardFlipDuration = 300;
const cardFlipSpread = 160;
const detailTilt = 8;
const detailCardsEntering = ref(false);
const detailCardsLeaving = ref(false);

type CoverSnapshot = { source: string; x: number; y: number };
let collectionCovers: CoverSnapshot[] = [];

function visibleCoverCards(canvas: Element, viewport: DOMRect): HTMLElement[] {
  return Array.from(canvas.querySelectorAll<HTMLElement>('[data-cover-tile]')).filter(card => {
    const bounds = card.getBoundingClientRect();
    return bounds.width > 0 && bounds.right > viewport.left && bounds.bottom > viewport.top
      && bounds.left < viewport.right && bounds.top < viewport.bottom;
  });
}

watch(mode, (next, previous) => {
  if (next === 'songs' && previous !== 'songs') {
    returnPosition.value = coverCanvas.value?.position();
    const canvas = coverCanvas.value?.$el as HTMLElement | undefined;
    const viewport = coverStage.value?.getBoundingClientRect();
    collectionCovers = canvas && viewport ? visibleCoverCards(canvas, viewport).flatMap(card => {
      const source = card.querySelector('.cover-card-art img')?.getAttribute('src');
      const bounds = card.getBoundingClientRect();
      return source ? [{ source, x: bounds.x + bounds.width / 2, y: bounds.y + bounds.height / 2 }] : [];
    }) : [];
  } else if (previous !== 'songs') {
    returnPosition.value = undefined;
    collectionCovers = [];
  }
}, { flush: 'sync' });
watch(activePlatform, () => {
  returnPosition.value = undefined;
  collectionCovers = [];
});

async function animateDetailCards(el: Element, entering: boolean, done: () => void): Promise<void> {
  if (el.getAttribute('data-cover-view') !== 'songs' || matchMedia('(prefers-reduced-motion: reduce)').matches) {
    done();
    return;
  }

  if (entering) {
    detailCardsEntering.value = true;
    await nextTick();
  }
  const viewport = coverStage.value?.getBoundingClientRect();
  if (!viewport) {
    if (entering) detailCardsEntering.value = false;
    done();
    return;
  }
  const cards = visibleCoverCards(el, viewport);
  for (let index = cards.length - 1; index > 0; index--) {
    const other = Math.floor(Math.random() * (index + 1));
    [cards[index], cards[other]] = [cards[other], cards[index]];
  }

  const canvas = el as HTMLElement;
  if (!entering) {
    detailCardsLeaving.value = true;
    canvas.style.zIndex = '1';
    canvas.inert = true;
  }
  const duration = cardTiltDuration + cardFlipDuration + cardFlipSpread;
  const tiltEnd = cardTiltDuration / duration;
  const tilted = { opacity: 1, transform: 'translate(0px, 0px) perspective(680px) rotate(0deg) rotateY(0deg)' };
  const direction = entering ? 'normal' : 'reverse';
  const options: KeyframeAnimationOptions = { duration, direction, fill: 'both' };
  const availableCovers = [...collectionCovers];
  const faces: HTMLImageElement[] = [];
  const animations: Animation[] = [];
  const radians = detailTilt * Math.PI / 180;
  const cosine = Math.cos(radians);
  const sine = Math.sin(radians);

  cards.forEach((card, index) => {
    const bounds = card.getBoundingClientRect();
    const x = bounds.x + bounds.width / 2;
    const y = bounds.y + bounds.height / 2;
    let closestIndex = -1;
    let distance = Infinity;
    for (const [coverIndex, cover] of availableCovers.entries()) {
      const squaredDistance = (cover.x - x) ** 2 + (cover.y - y) ** 2;
      if (squaredDistance >= distance) continue;
      closestIndex = coverIndex;
      distance = squaredDistance;
    }
    const cover = closestIndex < 0 ? undefined : availableCovers.splice(closestIndex, 1)[0];
    const dx = (cover?.x ?? x) - x;
    const dy = (cover?.y ?? y) - y;
    const localX = dx * cosine + dy * sine;
    const localY = dy * cosine - dx * sine;
    const upright = {
      opacity: cover ? 1 : 0,
      transform: `translate(${localX}px, ${localY}px) perspective(680px) rotate(${-detailTilt}deg) rotateY(0deg)`,
    };

    const delay = index / Math.max(1, cards.length - 1) * cardFlipSpread;
    const flipStart = (cardTiltDuration + delay) / duration;
    const flipMiddle = flipStart + cardFlipDuration / (2 * duration);
    const flipEnd = (cardTiltDuration + delay + cardFlipDuration) / duration;
    animations.push(card.animate([
      { ...upright, offset: 0, easing: 'cubic-bezier(.35,0,.25,1)' },
      { ...tilted, offset: tiltEnd },
      { ...tilted, offset: flipStart, easing: 'ease-in' },
      { opacity: 0, transform: 'translate(0px, 0px) perspective(680px) rotate(0deg) rotateY(90deg)', offset: flipMiddle },
      { opacity: 0, transform: 'translate(0px, 0px) perspective(680px) rotate(0deg) rotateY(-90deg)', offset: flipMiddle, easing: 'ease-out' },
      { ...tilted, offset: flipEnd },
      { ...tilted, offset: 1 },
    ], options));
    if (!cover) return;
    const face = document.createElement('img');
    face.src = cover.source;
    face.alt = '';
    face.className = 'cover-transition-face';
    card.append(face);
    faces.push(face);
    animations.push(face.animate([
      { opacity: 1, offset: 0, easing: 'steps(1, end)' },
      { opacity: 0, offset: flipMiddle },
      { opacity: 0, offset: 1 },
    ], options));
  });

  await Promise.allSettled(animations.map(animation => animation.finished));
  if (entering) detailCardsEntering.value = false;
  else detailCardsLeaving.value = false;
  done();
  animations.forEach(animation => animation.cancel());
  faces.forEach(face => face.remove());
}

function runShortcut(action: ShortcutAction): void {
  if (action === 'refresh') {
    void refreshLibrary();
    return;
  }
  if (action === 'volumeUp') {
    volume.value = Math.min(1, Math.round((volume.value + 0.05) * 100) / 100);
    return;
  }
  if (action === 'volumeDown') {
    volume.value = Math.max(0, Math.round((volume.value - 0.05) * 100) / 100);
    return;
  }
  if (action === 'toggle') {
    toggle();
    return;
  }
  if (mode.value !== 'songs' && !playbackQueue.value.length) return;
  move(action === 'next' ? 1 : -1);
}

function onKeydown(event: KeyboardEvent): void {
  if (isMobile || recordingShortcut.value || router.currentRoute.value.path !== '/') return;
  const combo = comboFromEvent(event);
  const target = event.target as HTMLElement | null;
  const typing = Boolean(
    target && (['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName) || target.isContentEditable),
  );
  if (event.key === 'F5') event.preventDefault();
  if (combo === shortcuts.refresh && (!typing || event.key === 'F5')) {
    event.preventDefault();
    if (!event.repeat) runShortcut('refresh');
    return;
  }
  if (router.currentRoute.value.query.panel) return;
  if (event.key === 'Escape' && (queueOpen.value || songSearchOpen.value || sceneSettingsOpen.value || lyricStylesOpen.value || orbitAnchorsOpen.value)) {
    queueOpen.value = sceneSettingsOpen.value = lyricStylesOpen.value = orbitAnchorsOpen.value = false;
    closeSongSearch();
    event.stopImmediatePropagation();
    return;
  }
  if (performance.now() - lastGlobalShortcut < 150) return;
  if (!typing && combo) {
    const action = (Object.keys(shortcuts) as ShortcutAction[]).find(
      (key) => key !== 'refresh' && shortcuts[key] === combo,
    );
    if (action) {
      event.preventDefault();
      runShortcut(action);
      return;
    }
  }
  if (event.key === 'Escape' && immersive.value) {
    immersive.value = false;
    stopFloatingFeed();
    void closeFloatingPlayer().catch(() => {});
    return;
  }
  if (event.key === 'Escape' && showLyrics.value) {
    closeLyrics();
    return;
  }
  if (event.key === 'Escape' && mode.value !== 'playlists') {
    backToPlaylists();
  }
}

async function playAndOpenLyrics(track: Track, queue = tracks.value): Promise<void> {
  const matchesPlayback = () => Boolean(audio.getAttribute('src') && nowPlaying.value &&
    trackKey(nowPlaying.value) === trackKey(track));
  const sourceMode = mode.value;
  if (!matchesPlayback()) await play(track, queue);
  const selected = sourceMode === 'search' ? selectedSearchItem.value?.track : selectedTrack.value;
  if (mode.value === sourceMode && selected && trackKey(selected) === trackKey(track) && matchesPlayback()) {
    await openLyrics();
  }
}

let playlistDetailLoading = false;

function activateCover(index: number): void {
  // A single tap opens the collection, on touch screens too. The old
  // "first tap reveals the caption, second tap opens" detour is gone.
  void pick(index);
}

async function pick(index: number, playFirst = false): Promise<void> {
  if (mode.value === 'search') {
    if (searchDetailLoading.value) return;
    searchIndex.value = index;
    const item = selectedSearchItem.value;
    const platform = resultsPlatform.value;
    if (!item || !platform || searchDetailLoading.value) return;
    if (item.track) {
      const queue = searchItems.value.flatMap(entry => entry.track ? [entry.track] : []);
      await playAndOpenLyrics(item.track, queue);
      return;
    }
    searchDetailLoading.value = true;
    const loadingToast = showLoadingToast('请稍候', '正在载入歌曲…');
    try {
      const list = await openSearchItem(platform, item);
      if (mode.value !== 'search' || selectedSearchItem.value !== item) return;
      if (!list.length) {
        dropToast(loadingToast);
        showToast('提示', '暂无可播放歌曲');
        return;
      }
      tracks.value = list;
      activeTrack.value = 0;
      searchReturn.value = true;
      mode.value = 'songs';
      loadImages(list);
      if (playFirst) await playAndOpenLyrics(list[0], list);
    } catch {
      if (mode.value === 'search' && selectedSearchItem.value === item) showToast('载入失败', '暂时无法载入歌曲');
    } finally {
      dropToast(loadingToast);
      searchDetailLoading.value = false;
    }
    return;
  }
  if (mode.value === 'songs') {
    const track = tracks.value[index];
    if (!track) return;
    activeTrack.value = index;
    await playAndOpenLyrics(track);
    return;
  }
  if (playlistDetailLoading) return;
  playlistDetailLoading = true;
  activePlaylist.value = index;
  let opened = false;
  try {
    opened = Boolean(await openPlaylist());
    if (playFirst && opened && tracks.value[0]) await playAndOpenLyrics(tracks.value[0]);
  } catch {
    showToast('载入失败', '暂时无法载入歌单');
  } finally {
    playlistDetailLoading = false;
  }
}

watch(active, (index) => {
  loadAround(index);
});

watch(showLyrics, (value) => {
  if (value) void acquireWakeLock();
  else releaseWakeLock();
});

function onVisibility(): void {
  if (document.visibilityState === 'visible') {
    if (showLyrics.value) void acquireWakeLock();
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    startTick();
    if (audio.src) currentTime.value = audio.currentTime;
  } else {
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
  }
}

onMounted(() => {
  document.addEventListener('visibilitychange', onVisibility);
});

watch([nowPlaying, videoTheme], ([track, isVideo]) => {
  if (!track || (!showLyrics.value && !wallpaperChannel) || isVideo) return;
  void loadLyrics(track);
});

watch(() => [qualityIdFor('netease'), qualityIdFor('qq'), qualityIdFor('kugou')], async (rates, previous) => {
  const track = nowPlaying.value;
  if (!track || !audio.src || pendingTrack) return;
  const platformIndex = track.source === 'kugou' ? 2 : track.source === 'qq' ? 1 : 0;
  const requested = rates[platformIndex];
  if (requested === previous[platformIndex]) return;
  const originalSource = audio.src;
  const qqQuality = qualityIdFor('qq');
  const url = track.source === 'kugou' ? await kugouTrackUrl(track, requested)
    : track.source === 'qq' && track.mid
    ? qqQuality === 'ape'
      ? (await qqMusicApe(track.mid)) ||
        (await qqMusicUrl(track.mid, 'flac')) ||
        (await qqMusicUrl(track.mid, '320'))
      : await qqMusicUrl(track.mid, qqQuality)
    : await fetchSongUrl(track.id, playQuality.value.br, playQuality.value.level);
  if (!url || url === originalSource || audio.src !== originalSource ||
      nowPlaying.value !== track || pendingTrack ||
      requested !== qualityIdFor(track.source ?? 'netease')) return;
  const wasPlaying = !audio.paused;
  const position = audio.currentTime;
  resumeAt = position;
  audio.src = url;
  if (wasPlaying) {
    try {
      await audio.play();
    } catch {
      if (track.source !== 'kugou' || nowPlaying.value !== track || audio.src !== url || pendingTrack) return;
      resumeAt = position;
      audio.src = originalSource;
      await audio.play().catch(() => {});
      showToast('切换音质失败', '已恢复原来的播放地址。');
    }
  }
});

watch(
  () => selectedCover.value,
  async (cover) => {
    if (!cover) {
      glow.value = '';
      return;
    }
    const known = colorCache.get(cover);
    if (known) {
      glow.value = known;
      void loadImage(cover);
      return;
    }
    void loadImage(cover);
    glow.value = await fetchCoverColor(cover);
    colorCache.set(cover, glow.value);
  },
  { immediate: true },
);

let activationCount = 0;
function onPlatformConnected(): void {
  const platform = localStorage.getItem('modo.platform');
  if (!platform || !platforms.some(item => item.id === platform)) return;
  if (platform !== activePlatform.value) {
    platformToken++;
    activePlatform.value = platform;
  }
  clearLibrary();
  void loadPlatformLibrary(true);
}
onActivated(() => {
  activationCount += 1;
  if (activationCount > 1 && libraryLoad.value?.phase !== 'loading') void syncPlatform();
});

onMounted(async () => {
  window.addEventListener('modo-platform-connected', onPlatformConnected);
  window.addEventListener('keydown', onKeydown);
  document.addEventListener('pointerdown', onSearchOutside, true);
  if (isMobile) {
    window.addEventListener('resize', onSearchViewportResize);
    window.visualViewport?.addEventListener('resize', onSearchViewportResize);
  }
  window.addEventListener('pointermove', onRevealPointer);
  window.addEventListener('pointerdown', onRevealPointer);
  window.addEventListener('pointerup', onControlRelease);
  window.addEventListener('pointercancel', onControlRelease);
  window.addEventListener('blur', resetControlInteraction);
  window.addEventListener('beforeunload', persistLast);
  void syncGlobalShortcuts();
  unlistenGlobalShortcut = await listenGlobalShortcut((action) => {
    lastGlobalShortcut = performance.now();
    runShortcut(action as ShortcutAction);
  });
  const tick = () => {
    if (document.hidden) { frame = 0; return; }
    if (!audio.paused) {
      currentTime.value = audio.currentTime;
      progress.value = audio.duration ? (audio.currentTime / audio.duration) * 100 : 0;
    }
    frame = requestAnimationFrame(tick);
  };
  startTick = () => {
    if (frame) return;
    frame = requestAnimationFrame(tick);
  };
  startTick();

  stateTimer = window.setInterval(() => {
    if (!audio.paused && nowPlaying.value) reportPlayState();
  }, 20000);

  void restoreLast();
  if (!libraryLoad.value) await loadPlatformLibrary();
});

onMounted(() => {
  audio.addEventListener('durationchange', () => {
    audioDuration.value = audio.duration || 0;
  });
  audio.addEventListener('loadedmetadata', () => {
    audioDuration.value = audio.duration || 0;
    if (resumeAt > 0) {
      audio.currentTime = resumeAt;
      resumeAt = -1;
    }
  });
  audio.addEventListener('timeupdate', () => {
    progress.value = audio.duration ? (audio.currentTime / audio.duration) * 100 : 0;
    currentTime.value = audio.currentTime;
    if (skippedStreak > 0 && audio.currentTime >= 3) skippedStreak = 0;
    if (Date.now() - lastPersist > 2000) {
      lastPersist = Date.now();
      persistLast();
    }
  });
  audio.addEventListener('play', () => {
    reportPlayState();
    playing.value = true;
  });
  audio.addEventListener('pause', () => {
    reportPlayState();
    persistLast();
    playing.value = false;
  });
  audio.volume = volume.value;
  audio.addEventListener('ended', () => {
    if (playMode.value === 'one') {
      audio.currentTime = 0;
      void audio.play().catch(() => { });
      return;
    }
    const queue = playbackQueue.value;
    const index = nowPlaying.value ? queue.findIndex(track => trackKey(track) === trackKey(nowPlaying.value!)) : -1;
    const advance = playMode.value === 'shuffle' && queue.length > 1
      ? 1 + Math.floor(Math.random() * (queue.length - 1)) : 1;
    const next = queue[(index + advance) % queue.length];
    if (next) void play(next, queue);
    else playing.value = false;
  });
});

let wallpaperChannel: BroadcastChannel | undefined;
let wallpaperTimer: number | undefined;
let wallpaperStarting = false;
let wallpaperBins = new Uint8Array(new ArrayBuffer(0));

let floatingChannel: BroadcastChannel | undefined;
let floatingTimer: number | undefined;

const floatingState = computed<FloatingState>(() => ({
  title: nowPlaying.value?.name ?? '',
  artist: nowPlaying.value?.artist ?? '',
  cover: images[nowPlaying.value?.cover ?? ''] ?? '',
  playing: playing.value,
  progress: progress.value,
  duration: audioDuration.value,
  lyric: lyricLines.value[activeLine.value]?.text ?? '',
  nextLyric: lyricLines.value[activeLine.value + 1]?.text ?? '',
  queueTracks: playbackQueue.value.map(track => ({
    key: trackKey(track), title: track.name, artist: track.artist,
  })),
  liked: currentLiked.value,
  mode: playMode.value,
  queueIndex: activeTrack.value,
}));

function sendFloatingState(): void {
  floatingChannel?.postMessage({ type: 'state', state: floatingState.value } satisfies FloatingIncoming);
}

function ensureFloatingChannel(): void {
  if (floatingChannel) return;
  floatingChannel = new BroadcastChannel(floatingChannelName);
  floatingChannel.onmessage = ({ data }: MessageEvent<FloatingOutgoing>) => {
    if (data.type === 'ready') {
      sendFloatingState();
      return;
    }
    if (data.type !== 'command') return;
    if (data.action === 'toggle') toggle();
    else if (data.action === 'next') move(1);
    else if (data.action === 'prev') move(-1);
    else if (data.action === 'seek' && typeof data.ratio === 'number') seekRatio(data.ratio);
    else if (data.action === 'like') void toggleLike();
    else if (data.action === 'mode') cycleMode();
    else if (data.action === 'play-index' && typeof data.index === 'number') {
      const track = playbackQueue.value[data.index];
      if (track) void play(track, playbackQueue.value);
    }
    else if (data.action === 'close') {
      immersive.value = false;
      window.clearInterval(floatingTimer);
      void closeFloatingPlayer().catch(() => {});
    }
  };
}

function stopFloatingFeed(): void {
  window.clearInterval(floatingTimer);
  floatingChannel?.close();
  floatingChannel = undefined;
}

const wallpaperContent = computed(() => ({
  trackDuration: audioDuration.value,
  theme: sceneTheme.value,
  flowStyle: flowLyricStyle.value,
  lines: lyricLines.value.map(line => ({ ...line })),
  title: nowPlaying.value?.name ?? '',
  artist: nowPlaying.value?.artist ?? '',
  cover: images[nowPlaying.value?.cover ?? ''] ?? '',
  color: glow.value || '#b9c7ff',
  glowColor: lyricGlowColor.value,
  glowPerCharacter: lyricGlow.value.perCharacter,
  backgroundRevision: sceneBackgrounds.value.length ? customBackground.value?.revision ?? 0 : null,
  backgroundInterval: customBackgroundInterval.value,
  backgroundRandomTransition: randomBackgroundTransition.value,
  backgroundTransition: backgroundTransition.value,
  backgroundImage: customBackgroundImage.value,
  video: videoTheme.value,
}));

function sendWallpaperContent(): void {
  wallpaperChannel?.postMessage({ type: 'content', content: wallpaperContent.value } satisfies WallpaperMessage);
}

function sendWallpaperPlayback(): void {
  if (!wallpaperChannel) return;
  const analyser = analyserNode.value;
  const binCount = analyser?.frequencyBinCount ?? 0;
  if (wallpaperBins.length !== binCount) wallpaperBins = new Uint8Array(new ArrayBuffer(binCount));
  analyser?.getByteFrequencyData(wallpaperBins);
  wallpaperChannel.postMessage({
    type: 'playback', time: audio.currentTime, rate: playbackRate.value, playing: playing.value,
    bins: wallpaperBins, sampleRate: analyser?.context.sampleRate ?? 44100,
  } satisfies WallpaperMessage);
}

function stopWallpaperFeed(): void {
  window.clearInterval(wallpaperTimer);
  wallpaperChannel?.close();
  wallpaperChannel = undefined;
}

watch(wallpaperContent, sendWallpaperContent);
watch([playing, playbackRate], sendWallpaperPlayback);
watch(desktopWallpaperEnabled, async (enabled) => {
  if (enabled) return;
  try {
    await invoke('stop_wallpaper');
    stopWallpaperFeed();
  } catch (error) {
    desktopWallpaperEnabled.value = true;
    showToast('无法关闭桌面壁纸', String(error));
  }
});

async function toggleImmersive(): Promise<void> {
  if (isAndroid) return;
  if (!desktopWallpaperEnabled.value) {
    const next = !immersive.value;
    immersive.value = next;
    if (next) {
      try {
        ensureFloatingChannel();
        await openFloatingPlayer();
        sendFloatingState();
        window.clearInterval(floatingTimer);
        floatingTimer = window.setInterval(sendFloatingState, 500);
      } catch (error) {
        immersive.value = false;
        stopFloatingFeed();
        showToast('无法打开悬浮播放器', String(error));
      }
    } else {
      window.clearInterval(floatingTimer);
      await closeFloatingPlayer().catch(() => {});
    }
    return;
  }
  if (wallpaperStarting) return;
  wallpaperStarting = true;
  try {
    if (!wallpaperChannel) {
      wallpaperChannel = new BroadcastChannel(wallpaperChannelName);
      wallpaperChannel.onmessage = ({ data }: MessageEvent<WallpaperMessage>) => {
        if (data.type !== 'ready') return;
        sendWallpaperContent();
        sendWallpaperPlayback();
      };
      wallpaperTimer = window.setInterval(sendWallpaperPlayback, 50);
    }
    await invoke('start_wallpaper');
    if (!desktopWallpaperEnabled.value) {
      await invoke('stop_wallpaper');
      stopWallpaperFeed();
      return;
    }
    sendWallpaperContent();
    sendWallpaperPlayback();
    await minimizeWindow();
  } catch (error) {
    stopWallpaperFeed();
    await invoke('stop_wallpaper').catch(() => {});
    showToast('无法开启桌面壁纸', String(error));
  } finally {
    wallpaperStarting = false;
  }
}

onBeforeUnmount(() => {
  window.removeEventListener('modo-platform-connected', onPlatformConnected);
  document.removeEventListener('pointerdown', onSearchOutside, true);
  window.removeEventListener('resize', onSearchViewportResize);
  window.visualViewport?.removeEventListener('resize', onSearchViewportResize);
  window.removeEventListener('keydown', onKeydown);
  window.removeEventListener('pointermove', onRevealPointer);
  window.removeEventListener('pointerdown', onRevealPointer);
  window.removeEventListener('pointerup', onControlRelease);
  window.removeEventListener('pointercancel', onControlRelease);
  window.removeEventListener('blur', resetControlInteraction);
  unlistenGlobalShortcut?.();
  window.clearInterval(stateTimer);
  window.clearTimeout(hideTimer);
  cancelAnimationFrame(frame);
  stopFloatingFeed();
  void closeFloatingPlayer().catch(() => {});
  void audioCtx?.close();
  audioCtx = null;
  window.removeEventListener('beforeunload', persistLast);
  document.removeEventListener('visibilitychange', onVisibility);
  releaseWakeLock();
  persistLast();
  audio.pause();
  audio.src = '';
  if (wallpaperChannel) {
    stopWallpaperFeed();
    void invoke('stop_wallpaper').catch(() => {});
  }
});
</script>

<template>
  <div class="relative flex min-h-0 flex-1 flex-col">
    <Transition
      enter-active-class="transition-opacity duration-700 ease-out"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition-opacity duration-500 ease-in"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
    </Transition>

    <Teleport to="body">
    <div aria-live="polite" class="fixed right-2.5 top-2.5 z-[80] flex w-[min(242px,calc(100vw-20px))] flex-col gap-1.5 sm:right-4 sm:top-4 sm:w-[330px] sm:gap-2 lg:top-14">
      <TransitionGroup
        enter-active-class="transition duration-300 ease-out"
        enter-from-class="translate-x-4 opacity-0"
        enter-to-class="translate-x-0 opacity-100"
        leave-active-class="transition duration-200 ease-in"
        leave-from-class="translate-x-0 opacity-100"
        leave-to-class="translate-x-4 opacity-0"
      >
        <div v-liquid-glass v-for="item in toasts" :key="item.id"
          class="liquid-glass relative flex items-start gap-2 rounded-lg px-2.5 py-2 pr-7 sm:gap-3 sm:px-4 sm:py-3.5 sm:pr-10">
          <span v-if="item.loading"
            class="grid h-6 w-6 shrink-0 place-items-center rounded-full bg-white/10 text-ink-dim sm:h-8 sm:w-8">
            <svg class="h-4 w-4 animate-spin fill-none stroke-current [stroke-width:1.8]" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 3a9 9 0 1 0 9 9" stroke-linecap="round" />
            </svg>
          </span>
          <span v-else class="grid h-6 w-6 shrink-0 place-items-center rounded-full bg-[#f56c6c]/15 text-[#f56c6c] sm:h-8 sm:w-8">
            <svg class="h-4 w-4 fill-none stroke-current [stroke-width:1.8]" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M12 8v5M12 16.5v.5" />
              <circle cx="12" cy="12" r="9" />
            </svg>
          </span>
          <div class="min-w-0 flex-1">
            <p class="m-0 text-xs font-medium text-ink sm:text-sm">{{ item.title }}</p>
            <p class="m-0 mt-0.5 text-[11px] leading-4 text-ink-dim sm:text-xs sm:leading-5">{{ item.message }}</p>
          </div>
          <div role="button" tabindex="0"
            class="absolute right-1 top-1 grid h-5 w-5 place-items-center rounded-full text-ink-faint transition hover:bg-white/10 hover:text-ink sm:right-2 sm:top-2 sm:h-6 sm:w-6"
            aria-label="关闭通知"
            @click="dropToast(item.id)"
            @keydown.enter.prevent="dropToast(item.id)">
            <svg class="h-3 w-3 fill-none stroke-current [stroke-width:1.8]" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </div>
        </div>
      </TransitionGroup>
    </div>

    </Teleport>

    <div ref="coverStage" class="cover-stage relative z-10 min-h-0 flex-1 overflow-hidden transition-[transform,opacity] duration-300"
      :class="sceneVisible ? 'pointer-events-none scale-[0.985] opacity-0' : 'opacity-100'"
      :inert="sceneVisible">
      <div ref="coverToolbar" class="home-header-inset pointer-events-none absolute inset-x-0 top-0 z-10">
      <header v-if="mode === 'playlists'" class="relative z-[35] flex min-h-8 shrink-0 items-center justify-between gap-2 sm:min-h-9 sm:gap-3"
        :class="{ 'compact-account': isMobile }">
        <div v-if="!loggedIn" class="guest-brand">
          <img :src="logoMark" alt="" width="20" height="20" />
          <span>MODO</span>
        </div>
        <div v-else class="flex min-w-0 items-center gap-2">
          <div v-liquid-glass class="account-profile liquid-glass flex min-w-0 items-center gap-1 rounded-full py-0.5 pl-0.5 pr-1.5 transition sm:gap-2.5 sm:py-1.5 sm:pl-1.5 sm:pr-2.5">
            <span class="account-avatar grid h-[18px] w-[18px] shrink-0 place-items-center overflow-hidden rounded-full bg-surface-raised sm:h-8 sm:w-8">
              <img v-if="avatar" :src="avatar" alt="" class="h-full w-full object-cover" />
              <PlatformIcon v-else :platform="current.id" :mark="current.mark" class="h-full w-full text-[11px] text-ink-faint" />
            </span>
            <span class="flex min-w-0 flex-col items-start leading-tight">
              <span class="account-name w-full max-w-[7em] truncate text-[9px] text-ink sm:max-w-[10em] sm:text-xs">{{ nickname || '已登录' }}</span>
              <span class="account-vip w-full truncate text-[7px] sm:mt-0.5 sm:text-[10px]" :class="loggedIn && vipType > 0 ? 'text-[var(--accent)]' : 'text-ink-faint'">
                {{ vipType > 0 ? '黑胶 VIP' : activePlatform === 'qq' ? 'QQ音乐' : activePlatform === 'kugou' ? '酷狗音乐' : '普通用户' }}
              </span>
            </span>
            <button
              v-if="loggedIn"
              type="button"
              class="account-refresh h-5 w-5 shrink-0 place-items-center rounded-full border-0 bg-transparent p-0 text-ink-faint transition hover:bg-white/10 hover:text-ink disabled:opacity-50"
              :disabled="refreshingLibrary"
              :aria-label="refreshingLibrary ? '正在刷新同步' : '刷新同步'"
              title="刷新同步"
              @click.stop="refreshLibrary"
              @keydown.enter.stop
            >
              <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.6]"
                :class="{ 'animate-spin': refreshingLibrary }" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M20 11a8 8 0 1 0-2 6M20 5v6h-6" />
              </svg>
            </button>
            <div
              v-if="loggedIn"
              role="button"
              tabindex="0"
              class="grid h-5 w-5 shrink-0 place-items-center rounded-full text-ink-faint transition hover:bg-white/10 hover:text-ink sm:ml-0.5 sm:h-6 sm:w-6"
              aria-label="退出登录"
              :aria-disabled="refreshingLibrary"
              title="退出登录"
              @click.stop="signOut"
              @keydown.enter.stop.prevent="signOut"
            >
              <svg class="h-3.5 w-3.5 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 24 24" aria-hidden="true">
                <path d="M9 4H5v16h4M13 8l4 4-4 4M17 12H9" />
              </svg>
            </div>
          </div>
        </div>

        <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
          <div v-if="loggedIn" ref="songSearchBox" class="relative" @focusout="onSearchFocusOut">
          <LiquidGlass as="form" class="account-action liquid-glass flex h-6 min-w-0 items-center overflow-hidden rounded-full transition-[width] duration-200 sm:h-9"
            :class="songSearchOpen ? 'w-[clamp(92px,34vw,150px)] sm:w-58' : 'w-6 sm:w-9'"
            role="search" @submit.prevent="findSongs()">
            <button :type="songSearchOpen ? 'submit' : 'button'" class="grid h-full w-6 shrink-0 place-items-center border-0 bg-transparent p-0 text-ink-dim hover:text-ink sm:w-9"
              aria-label="搜索" title="搜索" @pointerdown.prevent @click="!songSearchOpen && showSongSearch()">
              <svg class="h-3.5 w-3.5 fill-none stroke-current sm:h-4 sm:w-4" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
                <circle cx="10.5" cy="10.5" r="5.5" /><path d="m15 15 4 4" />
              </svg>
            </button>
            <template v-if="songSearchOpen">
              <input ref="songSearchInput" v-model="songQuery" type="search" enterkeyhint="search" maxlength="60" aria-label="搜索歌曲、歌单、专辑或歌手"
                placeholder="搜索音乐" class="song-search-input w-0 min-w-0 flex-1 appearance-none border-0 bg-transparent p-0 text-xs text-ink outline-none"
                @focus="showHotSearch" @keydown.esc.stop.prevent="closeSongSearch" />
              <button type="button" aria-label="收起搜索" title="收起搜索" class="grid h-full w-6 shrink-0 place-items-center border-0 bg-transparent p-0 text-ink-dim hover:text-ink sm:w-8"
                @click="closeSongSearch">
                <svg class="h-3.5 w-3.5 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18" /></svg>
              </button>
            </template>
          </LiquidGlass>
          <div v-liquid-glass v-if="songSearchOpen && (songSearchStatus || (!songQuery.trim() && hotSearchOpen) || searchSuggestions.length)"
            class="liquid-glass absolute inset-x-0 top-full z-20 mt-2 max-h-[min(45dvh,360px)] overflow-y-auto overscroll-contain rounded-xl p-1">
            <p v-if="songSearchStatus || (!songQuery.trim() && hotStatus)" role="status" class="m-0 px-2 py-1.5 text-xs text-ink-dim">{{ songSearchStatus || hotStatus }}</p>
            <template v-else>
              <p v-if="!songQuery.trim()" class="m-0 px-2 py-1 text-[10px] text-ink-faint">热搜</p>
              <button v-for="term in songQuery.trim() ? searchSuggestions : hotTerms" :key="term" type="button"
                class="block w-full truncate rounded-lg border-0 bg-transparent px-2 py-1.5 text-left text-xs text-ink hover:bg-white/8"
                :title="term" @pointerdown.prevent @click="songQuery = term; findSongs()">{{ term }}</button>
            </template>
          </div>
          </div>
          <div class="relative">
            <button v-liquid-glass type="button"
              class="account-action liquid-glass flex h-6 items-center gap-1 rounded-full px-1.5 text-ink-dim transition hover:bg-white/10 hover:text-ink sm:h-9 sm:gap-2 sm:px-3 sm:text-xs"
              :aria-label="'切换平台，当前 ' + current.name" :aria-expanded="menuOpen"
              @click="closeSongSearch(); menuOpen = !menuOpen">
              <PlatformIcon :platform="current.id" :mark="current.mark" class="h-4 w-4 rounded-full bg-white/8 text-[9px] text-ink sm:h-5 sm:w-5 sm:text-[10px]" />
              <span class="hidden sm:inline">{{ current.name }}</span>
              <svg class="h-3 w-3 fill-none stroke-current [stroke-width:1.6]" viewBox="0 0 12 12">
                <path d="M3 4.5 6 8l3-3.5" />
              </svg>
            </button>

            <div v-if="menuOpen" class="fixed inset-0 z-10" @click="menuOpen = false"></div>
            <Transition :css="false" @enter="popEnter" @leave="popLeave">
              <div v-liquid-glass v-if="menuOpen"
                class="liquid-glass-menu absolute right-0 top-full z-20 mt-2 w-[200px] overflow-hidden rounded-xl p-1">
                <div v-for="platform in platforms" :key="platform.id" role="button" tabindex="0"
                  class="flex w-full items-center gap-2 rounded-lg px-2.5 py-2 text-xs transition" :class="unavailable(platform)
                    ? 'cursor-not-allowed text-ink-faint'
                    : activePlatform === platform.id
                      ? 'bg-white/8 text-ink'
                      : 'text-ink-dim hover:bg-white/6 hover:text-ink'
                    " @click="choosePlatform(platform.id)">

                  <PlatformIcon :platform="platform.id" :mark="platform.mark" class="h-5 w-5 rounded-md bg-white/8 text-[10px]" />
                  <span class="relative min-w-0 truncate" :class="unavailable(platform) ? 'text-[#f56c6c]' : ''">{{ platform.name }}
                    <span v-if="unavailable(platform)" aria-hidden="true"
                      class="pointer-events-none absolute left-0 top-1/2 w-full border-t border-dashed border-[#f56c6c]"></span>
                  </span>
                  <svg v-if="unavailable(platform)" class="ml-auto h-3 w-3 flex-none fill-none stroke-[#f56c6c] [stroke-width:2.2]"
                    viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
                </div>
              </div>
            </Transition>
          </div>

          <RouterLink v-liquid-glass to="/settings"
            class="account-action account-settings liquid-glass grid h-6 w-6 place-items-center rounded-full text-ink-dim transition hover:bg-white/10 hover:text-ink sm:h-9 sm:w-9"
            aria-label="设置">
            <svg class="h-4 w-4 fill-none stroke-current [stroke-width:1.5]" viewBox="0 0 24 24">
              <circle cx="12" cy="12" r="3.2" />
              <path
                d="M19.4 13.5l1.8 1.3-2 3.4-2.2-1a7 7 0 0 1-1.9 1.1l-.3 2.4h-3.9l-.3-2.4a7 7 0 0 1-1.9-1.1l-2.2 1-2-3.4 1.8-1.3a7 7 0 0 1 0-2.2L3.5 8l2-3.4 2.2 1a7 7 0 0 1 1.9-1.1l.3-2.4h3.9l.3 2.4a7 7 0 0 1 1.9 1.1l2.2-1 2 3.4-1.8 1.3a7 7 0 0 1 0 2.2Z" />
            </svg>
          </RouterLink>
        </div>
      </header>
      <header v-else-if="mode === 'search'" class="flex shrink-0 flex-wrap items-center gap-2.5">
        <span v-if="isMobile" class="h-8 w-8 shrink-0 sm:h-9 sm:w-9" aria-hidden="true"></span>
        <div class="relative min-w-[9rem] flex-1" @focusout="onSearchPageFocusOut">
          <LiquidGlass as="form" role="search" class="account-action liquid-glass flex h-8 items-center overflow-hidden rounded-full sm:h-9"
            @submit.prevent="submitSearchPage()">
            <button type="submit" class="grid h-full w-8 shrink-0 place-items-center border-0 bg-transparent p-0 text-ink-dim hover:text-ink sm:w-9"
              aria-label="搜索" title="搜索">
              <svg class="h-3.5 w-3.5 fill-none stroke-current sm:h-4 sm:w-4" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" aria-hidden="true">
                <circle cx="10.5" cy="10.5" r="5.5" /><path d="m15 15 4 4" />
              </svg>
            </button>
            <input ref="searchPageInput" v-model="searchPageQuery" type="search" enterkeyhint="search" maxlength="60"
              :placeholder="searchablePlatform ? '搜索歌曲、歌单、专辑或歌手' : '当前平台暂不支持搜索'"
              :aria-label="'在当前结果中重新搜索，当前关键词 ' + searchTitle"
              :disabled="!searchablePlatform"
              class="song-search-input w-0 min-w-0 flex-1 appearance-none border-0 bg-transparent p-0 text-xs text-ink outline-none placeholder:text-ink-faint disabled:cursor-not-allowed disabled:opacity-50"
              @focus="searchPageOpen = true" @keydown.esc.stop.prevent="closeSearchPageSuggest" />
            <button v-if="searchPageQuery" type="button" class="grid h-full w-7 shrink-0 place-items-center border-0 bg-transparent p-0 text-ink-dim hover:text-ink sm:w-8"
              aria-label="清空关键词" title="清空" @click="clearSearchPage">
              <svg class="h-3 w-3 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="m6 6 12 12M18 6 6 18" /></svg>
            </button>
          </LiquidGlass>

          <div v-liquid-glass v-if="searchPageOpen && (searchPending || searchPageSuggestions.length)"
            class="liquid-glass absolute inset-x-0 top-full z-20 mt-2 max-h-[min(45dvh,360px)] overflow-y-auto overscroll-contain rounded-xl p-1">
            <p v-if="searchPending" role="status" class="m-0 px-2 py-1.5 text-xs text-ink-dim">搜索中…</p>
            <button v-for="term in searchPageSuggestions" :key="'p:' + term" type="button"
              class="block w-full truncate rounded-lg border-0 bg-transparent px-2 py-1.5 text-left text-xs text-ink hover:bg-white/8"
              :title="term" @pointerdown.prevent @click="searchPageQuery = term; submitSearchPage()">{{ term }}</button>
          </div>
        </div>

        <div class="flex w-full min-w-0 flex-wrap items-center gap-1.5" :aria-label="'搜索结果 ' + searchTitle">
          <button v-liquid-glass v-for="kind in SEARCH_KINDS" :key="kind.id" type="button"
            class="liquid-glass rounded-full px-2.5 py-1 text-xs"
            :class="searchKind === kind.id ? 'text-ink' : 'text-ink-faint hover:text-ink'"
            :aria-pressed="searchKind === kind.id" @click="selectSearchKind(kind.id)">{{ kind.label }}</button>
        </div>
      </header>
      <!-- 这一行原本在返回按钮旁边显示封面、集合名和歌曲数，读起来像重复的标题栏。
           保留一个等高占位，避免列表上移后钻到返回按钮下面。 -->
      <header v-else class="collection-heading-spacer" aria-hidden="true"></header>
      </div>

      <Transition name="library-reveal" mode="out-in">
      <GuestHome v-if="mode === 'playlists' && (!loggedIn || libraryPhase)" :platform="current" :top-inset="coverToolbarHeight"
        :phase="libraryPhase" @login="openLogin" @retry="loadPlatformLibrary(true)" @switch="switchGuestPlatform" />
      <section v-else class="absolute inset-0 z-0 flex min-h-0" :data-detail-leaving="detailCardsLeaving || undefined">
        <Transition :css="false" @enter="(element, done) => animateDetailCards(element, true, done)" @leave="(element, done) => animateDetailCards(element, false, done)">
          <CoverCanvas ref="coverCanvas" :key="mode === 'search' ? searchKind : mode" :cards="coverCards" :data-cover-view="mode"
            :top-inset="coverToolbarHeight + 12"
            :repeat="coverCards[0]?.key !== -1"
            :tilt="mode === 'songs' ? detailTilt : 0" :paused="sceneVisible || detailCardsEntering"
            :zoom="coverZoom" @update:zoom="setCoverZoom"
            :initial-position="mode !== 'songs' ? returnPosition : undefined">
            <template #default="{ card, index, tabbable, tileKey }">
              <div v-if="card" class="cover-card" :data-cover-tile="tileKey"
                :class="{ 'is-current': index === active }">
                <span class="cover-card-art" aria-hidden="true">
                    <span v-if="!card.cover || unavailableArtwork.has(card.cover)" class="cover-card-placeholder">♪</span>
                  <template v-else>
                    <span v-if="!readyArtwork.has(images[card.cover])" class="cover-card-skeleton"></span>
                    <img v-if="images[card.cover]" :src="images[card.cover]" alt="" loading="lazy" decoding="async"
                      draggable="false" :class="{ 'is-ready': readyArtwork.has(images[card.cover]) }"
                      @load="readyArtwork.add(images[card.cover])" @error="unavailableArtwork.add(card.cover)" />
                  </template>
                </span>
                <span class="cover-card-mask" aria-hidden="true"></span>
                <button type="button" class="cover-card-open" :tabindex="tabbable ? 0 : -1"
                  :aria-label="card.name" :aria-current="index === active ? 'true' : undefined"
                  @click="activateCover(index)">
                  <span class="cover-card-caption">
                    <span class="block truncate font-semibold" :title="card.name">{{ card.name }}</span>
                    <span v-if="card.subtitle" class="mt-1 block truncate text-xs text-white/80"
                      :title="card.subtitle">{{ card.subtitle }}</span>
                  </span>
                </button>
                <button v-if="card.key !== -1" type="button" class="cover-card-play" :tabindex="tabbable ? 0 : -1"
                  :aria-label="'播放' + card.name" @click="pick(index, true)">
                  <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5.5 19 12 8 18.5Z" /></svg>
                </button>
              </div>
            </template>
            <template #empty>
              <p class="m-0 py-6 text-center text-sm text-ink-dim" role="status">
                {{ searchFailures.includes(searchKind) ? '这类内容暂时搜不到' : '没有匹配结果' }}
              </p>
            </template>
          </CoverCanvas>
        </Transition>
      </section>
      </Transition>

    </div>

    <Teleport to="#global-player" defer>
      <div v-if="nowPlaying || (loggedIn && router.currentRoute.value.path === '/')" class="pointer-events-none absolute inset-0"
        @pointerenter="onControlPointerEnter" @pointerleave="onControlPointerLeave"
        @pointerdown="onControlPress" @keydown="revealControls">
    <PlayerBar
      v-model:playback-rate="playbackRate"
      :playback-rates="playbackRates"
      v-model:volume="volume"
      v-model:fadein="fadeIn"
      v-model:fadeout="fadeOut"
      :hidden="panelHidden"
      :immersive="immersive"
      :show-lyrics="sceneVisible"
      :show-lyric-styles="sceneVisible && sceneTheme === 'backlight' && !videoTheme"
      :show-orbit-anchors="sceneVisible && sceneTheme === 'christmas' && !videoTheme"
      :playing="playing"
      :progress="progress"
      :current-time="currentTime"
      :duration="audioDuration"
      :climax="climaxStart"
      :title="nowPlaying?.name ?? '未在播放'"
      :artist="nowPlaying?.artist ?? ''"
      :cover="images[nowPlaying?.cover ?? ''] ?? ''"
      :quality-name="currentQuality.name"
      :quality-id="quality"
      :qualities="qualities"
      :play-mode="playMode"
      :liked="currentLiked"
      :can-like="canLikeCurrent"
      :playlists="editablePlaylists"
      @toggle-like="toggleLike"
      @save-to-playlist="saveToPlaylist"
      :analyser="analyserNode"
      :accent-colors="themeStops"
      @toggle="toggle"
      @seek="seekRatio"
      @move="move"
      @cycle-mode="cycleMode"
      @select-quality="chooseQuality"
      @open-lyrics="openLyrics"
      @toggle-immersive="toggleImmersive"
      @open-queue="closeSongSearch(); queueOpen = true"
      @open-lyric-styles="lyricStylesOpen = true"
      @open-orbit-anchors="orbitAnchorsOpen = true"
    />
      </div>
    </Teleport>

    <div v-if="sceneVisible || mode !== 'playlists'" class="scene-toolbar home-header-inset pointer-events-none absolute inset-x-0 top-0 z-[25] flex justify-between"
      :class="{ 'scene-toolbar-hidden': sceneVisible && panelHidden }" :inert="sceneVisible && panelHidden"
      @pointerenter="sceneVisible && onControlPointerEnter($event)" @pointerleave="sceneVisible && onControlPointerLeave($event)"
      @pointerdown="sceneVisible && onControlPress($event)" @keydown="sceneVisible && revealControls()">
      <button v-liquid-glass type="button" class="pointer-events-auto liquid-glass grid h-8 w-8 place-items-center rounded-full text-ink-dim hover:text-ink sm:h-9 sm:w-9"
        aria-label="返回" title="返回" @click="backToPlaylists">
        <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m10 6-6 6 6 6M4 12h16" /></svg>
      </button>
      <button v-liquid-glass v-if="sceneVisible" type="button" class="pointer-events-auto liquid-glass grid h-8 w-8 place-items-center rounded-full" aria-label="场景设置" title="场景设置" @click="sceneSettingsOpen = true">
        <svg class="h-4 w-4 fill-none stroke-current" viewBox="0 0 24 24" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><path d="M4 8h8m4 0h4M4 16h4m4 0h8" /><circle cx="14" cy="8" r="2" /><circle cx="10" cy="16" r="2" /></svg>
      </button>
    </div>
    <LyricThemeDrawer v-if="sceneVisible" :open="sceneSettingsOpen" :show-background-loading="showBackgroundLoading" @background-error="showToast('自定义背景', $event)" @close="sceneSettingsOpen = false" />
    <LyricThemeDrawer v-if="sceneVisible && sceneTheme === 'backlight'" :open="lyricStylesOpen" lyric-styles @close="lyricStylesOpen = false" />
  <LyricThemeDrawer v-if="sceneVisible && sceneTheme === 'christmas'" :open="orbitAnchorsOpen" orbit-anchors @close="orbitAnchorsOpen = false" />

    <SideDrawer :open="queueOpen" title="播放列表" side="left" @close="queueOpen = false">
      <p v-if="!playbackQueue.length" class="text-xs text-ink-dim">播放列表为空。</p>
      <PlaybackTrackList :tracks="playbackQueue" :identify="trackKey" :current-key="nowPlaying ? trackKey(nowPlaying) : undefined"
        @select="chooseQueuedSong($event, playbackQueue)" />
    </SideDrawer>

    <LyricsEasterEggTheme v-if="videoTheme" :playing="playing"
      :playback-rate="playbackRate" :fullscreen="sceneVisible" />
    <div
      v-else
      class="fixed inset-0 flex flex-col items-center justify-center overflow-hidden rounded-[var(--window-radius)] bg-surface-base"
      :class="sceneVisible ? 'z-20' : 'pointer-events-none z-0'"
      :data-lyric-glow="lyricGlowColor ? (lyricGlow.perCharacter ? 'characters' : 'line') : undefined"
      :data-custom-lyric-background="activeBackgroundMedia ? '' : undefined"
      :style="{ '--lyric-glow-color': lyricGlowColor }"
      :aria-hidden="!sceneVisible">
      <LyricSceneBackdrop v-if="sceneBackground" :source="sceneBackground" :effect="sceneBackgroundEffect"
        @ready="backgroundMedia = $event" @failed="showToast('背景无法显示', '请尝试其他图片或视频格式。')" />

      <Transition name="theme-fade" mode="out-in">
        <component
          :is="lyricsThemeComponent"
          :key="sceneTheme"
          :background-only="!sceneVisible"
          :lines="sceneLines"
          :active="sceneVisible ? activeLine : 0"
          :lyric-style="sceneTheme === 'backlight' ? flowLyricStyle : undefined"
          :cover="images[nowPlaying?.cover || selectedCover] ?? ''"
          :glow-color="['rail', 'christmas', 'geometry', 'nightmarket', 'sword-lake'].includes(sceneTheme) ? lyricGlowColor : undefined"
          :glow-per-character="['rail', 'christmas', 'geometry', 'nightmarket', 'sword-lake'].includes(sceneTheme) ? lyricGlow.perCharacter : undefined"
          :custom-background="['christmas', 'geometry', 'starfield', 'sword-lake'].includes(sceneTheme) ? Boolean(activeBackgroundMedia) : undefined"
          :background-media="sceneTheme === 'nightmarket' ? activeBackgroundMedia : undefined"
          :title="nowPlaying?.name ?? ''"
          :artist="nowPlaying?.artist ?? ''"
          :analyser="analyserNode"
          :playing="playing"
          :track-duration="['christmas', 'retro-future', 'code-rain', 'sword-lake', 'arc-weld', 'blob', 'contour', 'snow-writing'].includes(sceneTheme) ? audioDuration : undefined"
          :orbit-anchor="sceneTheme === 'christmas' ? orbitAnchor : undefined"
          :time="(sceneTheme === 'arc-weld' || sceneTheme === 'blob') ? (sceneVisible ? currentTime : undefined)
            : ['christmas', 'book', 'retro-future', 'code-rain', 'sword-lake', 'contour', 'wisteria', 'snow-writing'].includes(sceneTheme) ? currentTime
            : sceneTheme === 'rail' ? Math.floor(currentTime)
            : ['ripple', 'flight', 'backlight', 'nightmarket', 'starfield'].includes(sceneTheme) ? Math.floor(currentTime * 20) / 20 : undefined"
        />
      </Transition>
    </div>


  </div>
</template>

<style scoped>
.library-reveal-enter-active { transition: opacity 250ms ease-out; }
.library-reveal-leave-active { transition: opacity 130ms ease-in; }
.library-reveal-enter-from, .library-reveal-leave-to { opacity: 0; }
@media (prefers-reduced-motion: reduce) {
  .library-reveal-enter-active, .library-reveal-leave-active { transition: none; }
}
.guest-brand {
  display: flex;
  align-items: center;
  gap: 9px;
  font-size: 13px;
  font-weight: 650;
  letter-spacing: .12em;
}
.guest-brand img { object-fit: contain; }

.cover-stage header > * { pointer-events: auto; }
[data-detail-leaving='true'] :deep([data-cover-view]:not([data-cover-view='songs'])) {
  visibility: hidden;
}
.cover-card {
  position: relative;
  box-sizing: border-box;
  width: 100%;
  aspect-ratio: 1;
  min-width: 0;
  overflow: hidden;
  border: 1px solid rgb(255 255 255 / 12%);
  border-radius: 14px;
  background: rgb(255 255 255 / 6%);
}
.cover-card:hover, .cover-card.is-current { border-color: rgb(255 255 255 / 46%); }
.cover-card-art {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  background: radial-gradient(circle at 31% 20%, #263348, #131b28 72%);
}
.cover-card-art img {
  position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover;
  opacity: 0; transition: opacity 230ms ease-out;
}
.cover-card-art img.is-ready { opacity: 1; }
.cover-card :deep(.cover-transition-face) {
  position: absolute;
  inset: 0;
  z-index: 2;
  display: block;
  width: 100%;
  height: 100%;
  object-fit: cover;
  pointer-events: none;
}
.cover-card-skeleton {
  position: absolute;
  inset: 0;
  overflow: hidden;
  display: grid;
  place-items: center;
  background: radial-gradient(circle at 31% 20%, #263348, #131b28 72%);
}
.cover-card-skeleton::after {
  width: 43%;
  aspect-ratio: 1;
  border-radius: 50%;
  border: 1px solid rgb(183 211 244 / 21%);
  box-shadow: inset 0 0 0 7px rgb(183 211 244 / 4%);
  content: '';
  animation: cover-skeleton-pulse 2s ease-in-out infinite alternate;
}
@keyframes cover-skeleton-pulse {
  from { opacity: .38; }
  to { opacity: .9; }
}
.collection-heading-spacer {
  min-height: 2rem;
}
@media (min-width: 640px) {
  .collection-heading-spacer {
    min-height: 2.25rem;
  }
}
@media (prefers-reduced-motion: reduce) {
  .cover-card-art img { transition: none; }
  .cover-card-skeleton::after { animation: none; }
}
.cover-card-placeholder { color: #a9c3e2; font-size: 25px; }
.cover-card-mask {
  position: absolute;
  inset: 0;
  background: linear-gradient(to top, rgb(0 0 0 / 88%), rgb(0 0 0 / 28%) 50%, transparent 78%);
  pointer-events: none;
}
.cover-card-mask, .cover-card-caption, .cover-card-play {
  opacity: 0;
  transition: opacity 160ms ease;
}
.cover-card-play { visibility: hidden; }
.cover-card:has(:focus-visible) :is(.cover-card-mask, .cover-card-caption, .cover-card-play) { opacity: 1; }
.cover-card:has(:focus-visible) .cover-card-play { visibility: visible; }
@media (hover: hover) {
  .cover-card:hover :is(.cover-card-mask, .cover-card-caption, .cover-card-play) { opacity: 1; }
  .cover-card:hover .cover-card-play { visibility: visible; }
}
@media (prefers-reduced-motion: reduce) {
  .cover-card-mask, .cover-card-caption, .cover-card-play { transition: none; }
}
.cover-card-open {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: flex-end;
  min-width: 0;
  border: 0;
  padding: 9px 10px;
  background: transparent;
  color: white;
  text-align: left;
  font: inherit;
  cursor: pointer;
}
.cover-card-open:has(+ .cover-card-play) { padding-right: 46px; }
.cover-card-open:focus-visible { outline-offset: -3px; }
.cover-card-caption { display: block; width: 100%; min-width: 0; font-size: 13px; }
.cover-card-play {
  position: absolute;
  right: 8px;
  bottom: 8px;
  display: grid;
  width: 32px;
  height: 32px;
  place-items: center;
  border: 1px solid rgb(255 255 255 / 35%);
  border-radius: 50%;
  padding: 0;
  background: rgb(0 0 0 / 48%);
  color: white;
  cursor: pointer;
}
.cover-card-play:hover { background: rgb(255 255 255 / 24%); }
.cover-card-play svg { width: 17px; height: 17px; fill: currentColor; }
/* Desktop draws a 50px transparent TitleBar over the page; every header row
   (account line, back button, search box, collection spacer) must sit below it.
   --home-titlebar-space is 0 on mobile, so this is a no-op there. */
.home-header-inset { padding-inline: 16px; padding-top: 12px; border-top: var(--home-titlebar-space, 0px) solid transparent; }
.compact-account { gap: 6px; }
.compact-account .account-profile { gap: 4px; padding: 2px 6px 2px 3px; }
.compact-account .account-avatar { width: 18px; height: 18px; }
.compact-account .account-name { font-size: 9px; }
.compact-account .account-vip { margin-top: 0; font-size: 7px; }
.compact-account .account-action { height: 24px; }
.compact-account .account-settings { width: 24px; }
.account-refresh { display: none; }
.compact-account .account-refresh { display: grid; }
@media (max-width: 767px), (hover: none) and (pointer: coarse) {
  .account-refresh { display: grid; }
}
@media (min-width: 640px) {
  .home-header-inset { padding-top: 16px; }
}
.scene-toolbar { transition: opacity 200ms ease, transform 260ms ease; }
.scene-toolbar-hidden { opacity: 0; transform: translateY(-12px); }
/* 空间模式切换的渐隐渐显（out-in：先淡出，再淡入） */
.theme-fade-leave-active { transition: opacity 220ms ease-in; }
.theme-fade-enter-active { transition: opacity 340ms ease-out; }
.theme-fade-enter-from,
.theme-fade-leave-to { opacity: 0; }
@media (prefers-reduced-motion: reduce) {
  .scene-toolbar { transition: none; }
  .theme-fade-leave-active,
  .theme-fade-enter-active { transition: none; }
}
@media (min-width: 1024px) {
  .home-header-inset { padding-inline: 32px; padding-top: 24px; }
}
.song-search-input::-webkit-search-cancel-button { appearance: none; }
</style>
