export type DownloadStatus =
  | "queued"
  | "downloading"
  | "paused"
  | "completed"
  | "failed"
  | "cancelled";

export interface DownloadRow {
  id: string;
  url: string;
  filename: string;
  destination: string;
  sizeBytes: number | null;
  downloadedBytes: number;
  status: DownloadStatus;
  error: string | null;
  startedAt: number;
  completedAt: number | null;
}
export interface BrowserInfo {
  key: string;
  name: string;
  installed: boolean;
}

export interface YtdlpOptions {
  format: string; // "m4a" | "mp3" | "opus" | "flac" | "wav" | "best"
  embedMetadata: boolean;
  embedThumbnail: boolean;
}
