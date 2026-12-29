export type RepeatMode = "off" | "all" | "one";
export type RgMode = "off" | "track" | "album";
export type VisualizerStyle = "bars" | "waveform" | "mirror";

export interface TrackRow {
  id: string;
  path: string;
  title: string | null;
  artist: string | null;
  album: string | null;
  duration_ms: number | null;
}

export interface AlbumRow {
  album: string;
  album_artist: string | null;
  year: number | null;
  track_count: number;
}

export interface ArtistRow {
  artist: string;
  track_count: number;
}

export interface PlaylistRow {
  id: string;
  name: string;
  track_count: number;
}

export interface HistoryRow {
  id: number;
  played_at: number;
  track: TrackRow;
}

export interface ScanReport {
  scanned: number;
  added: number;
  skipped_existing: number;
  failed: number;
}

export interface AudioDevice {
  name: string;
  displayName: string;
  isDefault: boolean;
}

export interface PlaybackOptions {
  speed: number;
  replaygainMode: RgMode;
  crossfadeSecs: number;
  fadeSkipOnTranscode: boolean;
}

export type SleepTimerInfo =
  | { kind: "end-of-track" }
  | { kind: "minutes"; remaining_secs: number };

export type SleepTimerKind = "end-of-track" | "minutes";

export interface EqPreset {
  id: string;
  name: string;
  gains: number[];
}

export interface EqState {
  enabled: boolean;
  preset: string;
  gains: number[];
}
