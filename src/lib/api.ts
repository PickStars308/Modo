import { apeAudioUrl } from './ape';
import { qishuiAuthCall } from './qishuiAuth';
import { invoke } from '@tauri-apps/api/core';

export interface QrPayload {
  key: string;
  url: string;
}

export interface QrState {
  code: number;
  message: string;
  nickname: string;
  avatar: string;
}

export interface Session {
  loggedIn: boolean;
  nickname: string;
  avatar: string;
  userId: number;
  vipType: number;
}

export interface Track {
  id: number;
  name: string;
  artist: string;
  cover: string;
  artistId?: number;
  mid?: string;
  source?: 'qq' | 'kugou' | 'qishui';
  hash?: string;
  qishuiId?: string;
  albumId?: number;
  albumAudioId?: number;
}

export interface Playlist {
  id: number;
  editable?: boolean;
  liked?: boolean;
  name: string;
  cover: string;
  count: number;
  chart?: boolean;
  rankCid?: number;
  qishuiId?: string;
  /// 车机版 playlist/detail 需要的归属信息。
  ownerId?: string;
  kind?: number;
}

export async function requestQr(): Promise<QrPayload> {
  return invoke<QrPayload>('qr_login_key');
}

export async function pollQr(key: string): Promise<QrState> {
  return invoke<QrState>('qr_login_check', { key });
}

export async function cachedSession(): Promise<boolean> {
  try {
    return await invoke<boolean>('session_cached');
  } catch {
    return false;
  }
}

export async function fetchSession(): Promise<Session> {
  try {
    return await invoke<Session>('login_status');
  } catch {
    return { loggedIn: false, nickname: '', avatar: '', userId: 0, vipType: 0 };
  }
}

export async function fetchSessionOrNull(): Promise<Session | null> {
  try {
    return await invoke<Session>('login_status');
  } catch {
    return null;
  }
}

export async function fetchImageData(url: string): Promise<string> {
  try {
    return await invoke<string>('image_data', { url });
  } catch {
    return '';
  }
}

export async function fetchSongUrl(id: number, br = 320000, level = 'exhigh'): Promise<string> {
  try {
    return await invoke<string>('song_url', { id, br, level });
  } catch {
    return '';
  }
}

export async function submitPlayState(
  id: number,
  progress: number,
  sessionId: string,
  playMode: string,
): Promise<boolean> {
  try {
    return await invoke<boolean>('play_state_submit', {
      id,
      progress: Math.max(0, Math.floor(progress)),
      sessionId,
      playMode,
    });
  } catch {
    return false;
  }
}

export async function fetchDailyRecommend(): Promise<Track[]> {
  try {
    return await invoke<Track[]>('daily_recommend');
  } catch {
    return [];
  }
}

export async function fetchToplist(): Promise<Playlist[]> {
  try {
    return await invoke<Playlist[]>('toplist');
  } catch {
    return [];
  }
}

export async function renamePlaylist(id: number, name: string): Promise<boolean> {
  try {
    return await invoke<boolean>('playlist_rename', { id, name });
  } catch {
    return false;
  }
}

export async function fetchLyric(id: number): Promise<string> {
  try {
    return await invoke<string>('lyric', { id });
  } catch {
    return '';
  }
}

export async function fetchCoverColor(url: string): Promise<string> {
  try {
    return await invoke<string>('cover_color', { url });
  } catch {
    return '';
  }
}

export async function fetchTracks(id: number): Promise<Track[]> {
  try {
    return await invoke<Track[]>('playlist_tracks', { id });
  } catch {
    return [];
  }
}

/// 网易云「我喜欢的音乐」：走 `/api/likelist` 取 id 列表再批量取详情。
export async function fetchLikedTracks(uid: number): Promise<Track[]> {
  return await invoke<Track[]>('liked_tracks', { uid });
}

/// 网易云红心 / 取消红心。返回操作后的状态，失败会抛错以便上层提示。
export async function likeTrack(id: number, like: boolean): Promise<boolean> {
  return await invoke<boolean>('like_track', { id, like });
}

/// 收藏歌曲到指定歌单（或从歌单移除）。与红心是两套不同接口。
export async function editPlaylistTracks(playlistId: number, trackId: number, remove = false): Promise<boolean> {
  return await invoke<boolean>('playlist_tracks_edit', { playlistId, trackId, remove });
}

export async function fetchPlaylists(uid: number): Promise<Playlist[]> {
  try {
    return await invoke<Playlist[]>('user_playlists', { uid });
  } catch {
    return [];
  }
}

export async function logout(): Promise<void> {
  await invoke('logout');
}

export interface QqQrPayload {
  key: string;
  image: string;
}

export interface QqQrState {
  status: 'waiting' | 'scanned' | 'expired' | 'confirmed';
  userId?: number;
  nickname?: string;
}

export interface QqSession {
  loggedIn: boolean;
  userId: number;
  nickname: string;
  avatar: string;
  vipType: number;
}

export async function qqLoginKey(): Promise<QqQrPayload> {
  return invoke<QqQrPayload>('qq_login_key');
}

export async function qqLoginCheck(key: string): Promise<QqQrState> {
  return invoke<QqQrState>('qq_login_check', { key });
}

export async function qqLoginStatus(): Promise<QqSession> {
  try {
    return await invoke<QqSession>('qq_music_status');
  } catch {
    return { loggedIn: false, userId: 0, nickname: '', avatar: '', vipType: 0 };
  }
}

export async function qqLoginStatusOrNull(): Promise<QqSession | null> {
  try {
    return await invoke<QqSession>('qq_music_status');
  } catch {
    return null;
  }
}

export async function qqLogout(): Promise<void> {
  await invoke('qq_music_logout');
}

export interface QqMusicQr {
  qrcodeId: string;
  image: string;
}

export async function qqMusicQr(): Promise<QqMusicQr> {
  return invoke<QqMusicQr>('qq_music_qr');
}

export async function qqMusicExchange(
  musicid: string,
  token: string,
  qrcodeId: string,
): Promise<QqSession> {
  return invoke<QqSession>('qq_music_exchange', { musicid, token, qrcodeId });
}

export interface QqProfile {
  userId: string;
  nickname: string;
  avatar: string;
  vipType: number;
}

export async function qqMusicProfile(): Promise<QqProfile | null> {
  try {
    return await invoke<QqProfile>('qq_music_profile');
  } catch {
    return null;
  }
}

export async function qqMusicCatalog(): Promise<Playlist[]> {
  try {
    const data = await invoke<{ playlists: Playlist[] }>('qq_music_catalog');
    return data.playlists ?? [];
  } catch {
    return [];
  }
}

export interface QqSong {
  mid: string;
  name: string;
  artist: string;
  artistMid: string;
  cover: string;
}

export async function qqMusicTracks(id: number, chart: boolean): Promise<QqSong[]> {
  try {
    const data = await invoke<{ songs: QqSong[] }>('qq_music_tracks', { id, chart });
    return data.songs ?? [];
  } catch {
    return [];
  }
}

export async function searchTracks(platform: string, keyword: string): Promise<Track[]> {
  if (platform === 'qq') {
    const songs = await invoke<QqSong[]>('search_qq', { keyword });
    return songs.map(song => ({
      id: 0, mid: song.mid, name: song.name, artist: song.artist, cover: song.cover, source: 'qq',
    }));
  }
  if (platform === 'kugou') return invoke<Track[]>('search_kugou', { keyword });
  if (platform === 'netease') return invoke<Track[]>('search_netease', { keyword });
  return [];
}

export const SEARCH_KINDS = [
  { id: 'song', label: '歌曲' },
  { id: 'playlist', label: '歌单' },
  { id: 'album', label: '专辑' },
  { id: 'artist', label: '歌手' },
] as const;
export type SearchKind = typeof SEARCH_KINDS[number]['id'];
export type SearchPlatform = 'netease' | 'qq' | 'kugou';

export interface SearchItem {
  id: string;
  name: string;
  cover: string;
  subtitle: string;
  kind: SearchKind;
  track?: Track;
}

export function searchPlatform(platform: string): SearchPlatform | null {
  return platform === 'netease' || platform === 'qq' || platform === 'kugou' ? platform : null;
}

export async function fetchHotSearch(platform: SearchPlatform): Promise<string[]> {
  const terms = await invoke<string[]>(`${platform}_hot_search`);
  return [...new Set(terms.map(term => term.trim()).filter(Boolean))].slice(0, 10);
}

export async function fetchSearchSuggestions(platform: SearchPlatform, keyword: string): Promise<string[]> {
  const terms = await invoke<string[]>(`${platform}_search_suggestions`, { keyword });
  return [...new Set(terms.map(term => term.trim()).filter(Boolean))].slice(0, 10);
}

export async function searchCatalog(platform: SearchPlatform, keyword: string, kind: SearchKind): Promise<SearchItem[]> {
  if (kind === 'song') {
    return (await searchTracks(platform, keyword)).map(track => ({
      id: String(track.mid || track.hash || track.id), name: track.name, cover: track.cover,
      subtitle: track.artist, kind, track,
    }));
  }
  const items = await invoke<Record<string, unknown>[]>(`search_${platform}_catalog`, { keyword, kind });
  return items.flatMap(item => {
    const field = (...keys: string[]): string => {
      for (const key of keys) {
        const value = item[key];
        if (typeof value === 'string' && value.trim()) return value;
        if (typeof value === 'number' && value > 0) return String(value);
      }
      return '';
    };
    const id = platform === 'netease' ? field('id') : platform === 'qq'
      ? kind === 'playlist' ? field('dissid', 'tid', 'id') : field('mid', 'albummid', 'albumMID', 'singermid', 'singerMID')
      : kind === 'playlist' ? field('GlobalCollectionID', 'global_collection_id', 'globalCollectionId', 'GlobalSpecialID', 'SpecialID', 'specialid', 'special_id')
        : kind === 'album' ? field('AlbumID', 'album_id', 'albumid', 'id') : field('AuthorID', 'SingerID', 'author_id', 'authorid', 'singerid', 'id');
    const name = field('name', 'title', 'dissname', 'albumName', 'albumname', 'album_name', 'AlbumName',
      'singerName', 'singername', 'SingerName', 'author_name', 'AuthorName', 'specialname', 'special_name', 'SpecialName');
    if (!id || !name) return [];
    const directCover = field('coverImgUrl', 'picUrl', 'img1v1Url', 'pic', 'picurl', 'cover', 'logo', 'pic_url', 'image',
      'img', 'imgurl', 'Image', 'Img', 'img_url', 'ImgUrl', 'cover_url');
    const fallback = platform === 'qq' && kind !== 'playlist'
      ? `https://y.gtimg.cn/music/photo_new/${kind === 'album' ? 'T002' : 'T001'}R300x300M000${id}.jpg` : '';
    const rawCover = (directCover || fallback).replace('{size}', '400');
    const cover = rawCover.startsWith('//') ? `https:${rawCover}` : rawCover;
    const artist = item.artist as { name?: string } | undefined;
    const subtitle = (kind === 'album' ? artist?.name || field('singername', 'singerName', 'SingerName', 'author_name') : '')
      || SEARCH_KINDS.find(entry => entry.id === kind)!.label;
    return [{ id, name, cover, subtitle, kind }];
  });
}

export async function openSearchItem(platform: SearchPlatform, item: SearchItem): Promise<Track[]> {
  if (item.track) return [item.track];
  const { id, kind } = item;
  if (platform === 'netease') {
    if (kind === 'playlist') return fetchTracks(Number(id));
    const command = kind === 'album' ? 'netease_album_tracks' : 'artist_songs';
    return invoke<Track[]>(command, { id: Number(id) });
  }
  if (platform === 'kugou') {
    const tracks = await invoke<Track[]>('kugou_catalog_tracks', { id, kind });
    return tracks.map(track => ({ ...track, cover: track.cover || item.cover, artist: track.artist || (kind === 'artist' ? item.name : '') }));
  }
  const songs = kind === 'playlist' ? await qqMusicTracks(Number(id), false) : await invoke<QqSong[]>('qq_catalog_tracks', { id, kind });
  return songs.map(song => ({
    id: 0, mid: song.mid, name: song.name, artist: song.artist, cover: song.cover || item.cover, source: 'qq',
  }));
}

export async function qqMusicUrl(mid: string, quality: string): Promise<string> {
  try {
    return await invoke<string>('qq_music_url', { mid, quality });
  } catch {
    return '';
  }
}

export interface KugouQr {
  key: string;
  image: string;
}

export async function kugouQr(): Promise<KugouQr> {
  return invoke<KugouQr>('kugou_qr');
}

export interface KugouQrCheck {
  status: number;
  token: string;
  userId: unknown;
}

export async function kugouQrCheck(key: string): Promise<KugouQrCheck> {
  return invoke<KugouQrCheck>('kugou_qr_check', { key });
}

export async function kugouLoginStatus(): Promise<{
  loggedIn: boolean;
  userId: string;
  nickname: string;
  avatar: string;
}> {
  try {
    return await invoke('kugou_status');
  } catch {
    return { loggedIn: false, userId: '', nickname: '', avatar: '' };
  }
}

export async function kugouUserPlaylists(): Promise<Playlist[]> {
  try {
    const data = await invoke<{ playlists: Playlist[] }>('kugou_user_playlists', { page: 1 });
    return data.playlists ?? [];
  } catch {
    return [];
  }
}

export async function kugouRankCatalog(): Promise<Playlist[]> {
  try {
    const data = await invoke<{ playlists: Playlist[] }>('kugou_rank_catalog');
    return data.playlists ?? [];
  } catch {
    return [];
  }
}

export async function kugouRankTracks(rankId: number, rankCid: number): Promise<Track[]> {
  try {
    const data = await invoke<{ tracks: Track[] }>('kugou_rank_tracks', { rankId, rankCid });
    return (data.tracks ?? []).map((track) => ({ ...track, source: 'kugou' as const }));
  } catch {
    return [];
  }
}

export async function kugouPlaylistTracks(listid: number): Promise<Track[]> {
  try {
    const data = await invoke<{ tracks: Track[] }>('kugou_playlist_tracks', { listid });
    return (data.tracks ?? []).map((track) => ({ ...track, source: 'kugou' as const }));
  } catch {
    return [];
  }
}

export async function kugouDaily(): Promise<Track[]> {
  try {
    const data = await invoke<{ tracks: Track[] }>('kugou_daily');
    return (data.tracks ?? []).map((track) => ({ ...track, source: 'kugou' as const }));
  } catch {
    return [];
  }
}

export interface QishuiSession {
  loggedIn: boolean;
  loginMode?: 'pc' | 'car';
  nickname: string;
  avatar: string;
  userId: string;
}

export async function qishuiQr(): Promise<{
  image: string;
  key: string;
  kind: string;
  scanUrl: string;
}> {
  return qishuiAuthCall('qr');
}

export async function qishuiQrCheck(): Promise<
  QishuiSession & { status: string; message?: string; retryAfter?: number; errorCode?: number; upstreamMessage?: string; diagnostic?: string }
> {
  return qishuiAuthCall('check');
}

/// 车机版扫码登录。比 PC 版多产出 ticket-guard 凭证，从而解锁
/// 「最近播放」等 `open.douyin.com/api/luna/v1/platform/*` 接口。
export async function qishuiCarQr(): Promise<{ token: string; image: string }> {
  return await invoke('qishui_car_login_start');
}

export async function qishuiCarQrCheck(): Promise<
  QishuiSession & { status: string; message?: string; retryAfter?: number; errorCode?: number; upstreamMessage?: string; diagnostic?: string }
> {
  return await invoke('qishui_car_login_check');
}

export async function qishuiStatus(): Promise<QishuiSession> {
  try {
    return await invoke('qishui_status');
  } catch {
    return { loggedIn: false, nickname: '', avatar: '', userId: '' };
  }
}

export async function qishuiLogout(): Promise<void> {
  try {
    await invoke('qishui_logout');
  } catch {
    // ignore
  }
}

export async function qishuiCatalog(): Promise<Playlist[]> {
  const data = await invoke<{ playlists: Playlist[] }>('qishui_catalog');
  return data.playlists ?? [];
}

export async function qishuiMyPlaylists(): Promise<Playlist[]> {
  const data = await invoke<{ playlists: Playlist[] }>('qishui_my_playlists');
  return data.playlists ?? [];
}

export async function qishuiTracks(playlistId: string, ownerId?: string, kind?: number): Promise<Track[]> {
  // 有 ownerId（车机歌单）就走车机 detail，否则退回 PC 链路。
  if (ownerId) {
    try {
      return await qishuiCarPlaylistTracks(playlistId, ownerId, kind);
    } catch {
      // 车机凭证失效时退回 PC 链路，仍能取到曲目。
    }
  }
  try {
    const data = await invoke<{ tracks: Track[] }>('qishui_tracks', { playlistId });
    return (data.tracks ?? []).map((track) => ({ ...track, source: 'qishui' as const }));
  } catch {
    return [];
  }
}

/// 「最近播放」走车机开放接口，需要车机登录凭证（过期会抛错，让上层提示真正的原因）。
export async function qishuiRecentPlayed(): Promise<Track[]> {
  const data = await invoke<{ tracks: Track[] }>('qishui_recent_played');
  return (data.tracks ?? []).map((track) => ({ ...track, source: 'qishui' as const }));
}

/// 车机版歌单曲目（`open.douyin.com/…/playlist/detail/`）。
export async function qishuiCarPlaylistTracks(playlistId: string, ownerId?: string, kind?: number): Promise<Track[]> {
  const data = await invoke<{ tracks: Track[] }>('qishui_car_playlist_tracks', { playlistId, ownerId, kind });
  return (data.tracks ?? []).map((track) => ({ ...track, source: 'qishui' as const }));
}

export async function qishuiUrl(trackId: string): Promise<string> {
  try {
    return await invoke<string>('qishui_url', { trackId });
  } catch {
    return '';
  }
}

export async function qishuiAudio(url: string): Promise<string> {
  try {
    return await invoke<string>('qishui_audio', { url });
  } catch {
    return '';
  }
}

export async function qishuiLyric(trackId: string): Promise<string> {
  try {
    return await invoke<string>('qishui_lyric', { trackId });
  } catch {
    return '';
  }
}

export async function kugouUrl(
  hash: string,
  albumId: number,
  albumAudioId: number,
  quality = '128',
): Promise<string> {
  try {
    return await invoke<string>('kugou_url', { hash, albumId, albumAudioId, quality });
  } catch {
    return '';
  }
}

export async function kugouClimax(hash: string): Promise<number> {
  try {
    return await invoke<number>('kugou_climax', { hash });
  } catch {
    return 0;
  }
}

export async function fetchKugouLyric(hash: string): Promise<string> {
  try {
    return await invoke<string>('kugou_lyric', { hash });
  } catch {
    return '';
  }
}

export async function kugouLogout(): Promise<void> {
  try {
    await invoke('kugou_logout');
  } catch {
    // ignore
  }
}

/// QQ 音乐 APE 无损档。
///
/// `qq_music_ape` 只返回同源媒体地址（`/media/ape/<mid>`，由 Go 侧下载并缓存），
/// 真正的解码发生在前端：wasm 版 `oxideav-ape` 在 worker 里把 APE 解成整首 WAV
/// blob，因此可以播放完整曲目并自由拖动进度。任何一步失败都返回空串，调用方会
/// 回退到 FLAC / 320。
export async function qqMusicApe(mid: string): Promise<string> {
  try {
    const source = await invoke<string>('qq_music_ape', { mid });
    if (!source) return '';
    return await apeAudioUrl(mid, source);
  } catch {
    return '';
  }
}

export async function startDesktopIconAnimation(): Promise<void> {
  try {
    await invoke('start_desktop_icon_animation');
  } catch {
    // 桌面图标动画仅 Windows 桌面模式可用。
  }
}

export async function stopDesktopIconAnimation(): Promise<void> {
  try {
    await invoke('stop_desktop_icon_animation');
  } catch {
    // 桌面图标动画仅 Windows 桌面模式可用。
  }
}

export async function fetchQqLyric(mid: string): Promise<string> {
  try {
    return await invoke<string>('qq_music_lyric', { mid });
  } catch {
    return '';
  }
}
