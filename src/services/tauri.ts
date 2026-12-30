import { invoke } from "@tauri-apps/api/core";
import type {
  TrackRow,
  AlbumRow,
  ArtistRow,
  PlaylistRow,
  HistoryRow,
  RepeatMode,
  ScanReport,
  AudioDevice,
  RgMode,
  PlaybackOptions,
  SleepTimerInfo,
  SleepTimerKind,
  EqPreset,
  EqState,
  VisualizerStyle,
} from "../types/audio";
import type { Lyrics, ProviderInfo } from "../types/lyrics";
import type { SearchResult, SearchKind } from "../types/online";
import type {
  DownloadRow,
  BrowserInfo,
  YtdlpOptions,
} from "../types/downloads";
import type { DiscordConfig, DiscordStatus } from "../types/discord";
import type { DuplicateGroup, EditMeta } from "../types/library";

export const api = {
  // ---- Library ----
  importFiles: (paths: string[]) => invoke<number>("import_files", { paths }),
  scanFolder: (path: string) => invoke<ScanReport>("scan_folder", { path }),
  getMusicFolder: () => invoke<string | null>("get_music_folder"),

  listTracks: () => invoke<TrackRow[]>("list_tracks"),
  searchTracks: (query: string) =>
    invoke<TrackRow[]>("search_tracks", { query }),
  listAlbums: () => invoke<AlbumRow[]>("list_albums"),
  listAlbumTracks: (album: string, albumArtist: string | null) =>
    invoke<TrackRow[]>("list_album_tracks", { album, albumArtist }),
  listArtists: () => invoke<ArtistRow[]>("list_artists"),
  listArtistTracks: (artist: string) =>
    invoke<TrackRow[]>("list_artist_tracks", { artist }),

  // ---- Playlists ----
  listPlaylists: () => invoke<PlaylistRow[]>("list_playlists"),
  createPlaylist: (name: string) =>
    invoke<PlaylistRow>("create_playlist", { name }),
  renamePlaylist: (id: string, name: string) =>
    invoke<void>("rename_playlist", { id, name }),
  deletePlaylist: (id: string) => invoke<void>("delete_playlist", { id }),
  addToPlaylist: (playlistId: string, trackId: string) =>
    invoke<void>("add_to_playlist", { playlistId, trackId }),
  removeFromPlaylist: (playlistId: string, trackId: string) =>
    invoke<void>("remove_from_playlist", { playlistId, trackId }),
  listPlaylistTracks: (playlistId: string) =>
    invoke<TrackRow[]>("list_playlist_tracks", { playlistId }),

  // ---- Favorites ----
  toggleFavorite: (trackId: string) =>
    invoke<boolean>("toggle_favorite", { trackId }),
  listFavorites: () => invoke<TrackRow[]>("list_favorites"),
  listFavoriteIds: () => invoke<string[]>("list_favorite_ids"),

  // ---- History ----
  listHistory: (limit = 100) => invoke<HistoryRow[]>("list_history", { limit }),
  clearHistory: () => invoke<void>("clear_history"),

  // ---- Artwork ----
  ensureTrackArtwork: (trackId: string) =>
    invoke<string | null>("ensure_track_artwork", { trackId }),

  // ---- Player ----
  playTrack: (path: string, queue: string[], index: number) =>
    invoke<void>("play_track", { path, queue, index }),
  playNext: () => invoke<TrackRow | null>("play_next"),
  playPrevious: () => invoke<TrackRow | null>("play_previous"),
  togglePause: () => invoke<void>("toggle_pause"),
  stop: () => invoke<void>("stop"),
  seek: (positionMs: number) => invoke<void>("seek", { positionMs }),
  setVolume: (volume: number) => invoke<void>("set_volume", { volume }),
  setShuffle: (on: boolean) => invoke<void>("set_shuffle", { on }),
  setRepeat: (mode: RepeatMode) => invoke<void>("set_repeat", { mode }),
  getPosition: () => invoke<number>("get_position"),
  clearQueue: () => invoke<void>("clear_queue"),
  setQueueOnly: (queue: string[], index: number) =>
    invoke<void>("set_queue_only", { queue, index }),
  audioCacheClear: () => invoke<number>("audio_cache_clear"),

  // ---- Audio devices ----
  listAudioDevices: () => invoke<AudioDevice[]>("list_audio_devices"),
  getAudioDevice: () => invoke<string | null>("get_audio_device"),
  setAudioDevice: (device: string | null) =>
    invoke<string | null>("set_audio_device", { device }),

  // ---- Playback options ----
  getPlaybackOptions: () => invoke<PlaybackOptions>("get_playback_options"),
  setPlaybackSpeed: (speed: number) =>
    invoke<number>("set_playback_speed", { speed }),
  setReplaygainMode: (mode: RgMode) =>
    invoke<void>("set_replaygain_mode", { mode }),
  setCrossfadeSecs: (secs: number) =>
    invoke<void>("set_crossfade_secs", { secs }),
  setFadeSkipOnTranscode: (on: boolean) =>
    invoke<void>("set_fade_skip_on_transcode", { on }),

  // ---- Sleep timer ----
  sleepTimerGet: () => invoke<SleepTimerInfo | null>("sleep_timer_get"),
  sleepTimerSet: (kind: SleepTimerKind, minutes?: number) =>
    invoke<void>("sleep_timer_set", { kind, minutes: minutes ?? null }),
  sleepTimerCancel: () => invoke<void>("sleep_timer_cancel"),

  // ---- Equalizer ----
  eqPresets: () => invoke<EqPreset[]>("eq_presets"),
  getEq: () => invoke<EqState>("get_eq"),
  setEq: (eq: EqState) => invoke<void>("set_eq", { eq }),

  // ---- Visualizer ----
  visualizerSpectrum: () => invoke<number[]>("visualizer_spectrum"),
  visualizerWaveform: () => invoke<number[]>("visualizer_waveform"),
  visualizerSetEnabled: (enabled: boolean) =>
    invoke<void>("visualizer_set_enabled", { enabled }),
  visualizerGetStyle: () => invoke<string>("visualizer_get_style"),
  visualizerSetStyle: (style: VisualizerStyle) =>
    invoke<void>("visualizer_set_style", { style }),

  // ---- v1.8.0: Library power features ----
  findDuplicates: () => invoke<DuplicateGroup[]>("find_duplicates"),
  deleteDuplicate: (trackId: string, deleteFile: boolean) =>
    invoke<void>("delete_duplicate", { trackId, deleteFile }),
  editTrackMetadata: (trackId: string, edit: EditMeta) =>
    invoke<TrackRow>("edit_track_metadata", { trackId, edit }),
  editTrackArtwork: (trackId: string, imagePath: string) =>
    invoke<string | null>("edit_track_artwork", { trackId, imagePath }),
  watcherStart: (folder: string) => invoke<void>("watcher_start", { folder }),
  watcherStop: () => invoke<void>("watcher_stop"),
  watcherStatus: () => invoke<string | null>("watcher_status"),

  // ---- Lyrics ----
  lyricsFetch: (
    path: string,
    force = false,
    titleOverride?: string,
    artistOverride?: string,
  ) =>
    invoke<Lyrics | null>("lyrics_fetch", {
      path,
      force,
      titleOverride: titleOverride ?? null,
      artistOverride: artistOverride ?? null,
    }),
  lyricsCacheClear: () => invoke<void>("lyrics_cache_clear"),
  lyricsProvidersList: () => invoke<ProviderInfo[]>("lyrics_providers_list"),
  lyricsProvidersSetEnabled: (id: string, enabled: boolean) =>
    invoke<void>("lyrics_providers_set_enabled", { id, enabled }),
  lyricsProvidersReorder: (ids: string[]) =>
    invoke<void>("lyrics_providers_reorder", { ids }),
  lyricsProvidersReset: () => invoke<ProviderInfo[]>("lyrics_providers_reset"),
  lrcredGetUserAgent: () => invoke<string | null>("lrcred_get_user_agent"),
  lrcredSetUserAgent: (userAgent: string) =>
    invoke<void>("lrcred_set_user_agent", { userAgent }),

  // ---- YouTube search ----
  youtubeSearch: (query: string, kind: SearchKind) =>
    invoke<SearchResult[]>("youtube_search", { query, kind }),
  youtubeSetApiKey: (key: string) =>
    invoke<void>("youtube_set_api_key", { key }),
  youtubeGetApiKey: () => invoke<string | null>("youtube_get_api_key"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  // ---- Downloads ----
  downloadStart: (url: string) => invoke<string>("download_start", { url }),
  downloadPause: (id: string) => invoke<void>("download_pause", { id }),
  downloadResume: (id: string) => invoke<void>("download_resume", { id }),
  downloadCancel: (id: string) => invoke<void>("download_cancel", { id }),
  downloadRemove: (id: string) => invoke<void>("download_remove", { id }),
  downloadList: () => invoke<DownloadRow[]>("download_list"),
  downloadGet: (id: string) =>
    invoke<DownloadRow | null>("download_get", { id }),
  downloadOpenFolder: (id: string) =>
    invoke<void>("download_open_folder", { id }),
  downloadGetDir: () => invoke<string>("download_get_dir"),
  downloadSetDir: (dir: string) => invoke<void>("download_set_dir", { dir }),

  // ---- yt-dlp ----
  ytdlpGetPath: () => invoke<string | null>("ytdlp_get_path"),
  ytdlpSetPath: (path: string) => invoke<void>("ytdlp_set_path", { path }),
  ytdlpGetCookiesFromBrowser: () =>
    invoke<string | null>("ytdlp_get_cookies_from_browser"),
  ytdlpSetCookiesFromBrowser: (browser: string) =>
    invoke<void>("ytdlp_set_cookies_from_browser", { browser }),
  ytdlpGetExtraArgs: () => invoke<string | null>("ytdlp_get_extra_args"),
  ytdlpSetExtraArgs: (args: string) =>
    invoke<void>("ytdlp_set_extra_args", { args }),
  ytdlpAvailableBrowsers: () =>
    invoke<BrowserInfo[]>("ytdlp_available_browsers"),
  ytdlpGetOptions: () => invoke<YtdlpOptions>("ytdlp_get_options"),
  ytdlpSetOptions: (options: YtdlpOptions) =>
    invoke<void>("ytdlp_set_options", { options }),

  // ---- Discord ----
  discordGetConfig: () => invoke<DiscordConfig>("discord_get_config"),
  discordSetConfig: (cfg: DiscordConfig) =>
    invoke<void>("discord_set_config", { cfg }),
  discordGetStatus: () => invoke<DiscordStatus>("discord_get_status"),
};
