export interface DuplicateTrack {
  id: string;
  path: string;
  title: string | null;
  artist: string | null;
  album: string | null;
  durationMs: number | null;
  bitrateHint: string | null;
  suggestedKeep: boolean;
}

export interface DuplicateGroup {
  tracks: DuplicateTrack[];
  reason: string;
}

export interface EditMeta {
  title: string | null;
  artist: string | null;
  album: string | null;
  albumArtist: string | null;
  year: number | null;
  genre: string | null;
}
