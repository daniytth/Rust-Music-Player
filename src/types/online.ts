export type SearchKind = "video" | "channel" | "playlist";

export interface SearchResult {
  id: string;
  kind: SearchKind;
  title: string;
  thumbnailUrl: string | null;
  channelTitle: string | null;
  sourceUrl: string;
}