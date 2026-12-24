export type SyncType = "none" | "line" | "word" | "syllable";

export interface LyricWord {
  startMs: number;
  endMs: number | null;
  text: string;
}

export interface LyricLine {
  startMs: number | null;
  endMs: number | null;
  text: string;
  words: LyricWord[];
  translation: string | null;
}

export interface Lyrics {
  providerId: string;
  syncType: SyncType;
  lines: LyricLine[];
  raw: string;
  title: string | null;
  artist: string | null;
  album: string | null;
  durationMs: number | null;
  fetchedAt: number;
}

export interface ProviderInfo {
  id: string;
  name: string;
  syncCapability: SyncType;
  implemented: boolean;
  enabled: boolean;
  priority: number;
}