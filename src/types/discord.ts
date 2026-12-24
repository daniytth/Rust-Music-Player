export interface DiscordConfig {
  enabled: boolean;
  appId: string;
  largeImageKey: string;
  showTitle: boolean;
  showArtist: boolean;
  showAlbum: boolean;
  showElapsed: boolean;
  hideWhenPaused: boolean;
}

export interface DiscordStatus {
  connected: boolean;
  username: string | null;
  error: string | null;
}