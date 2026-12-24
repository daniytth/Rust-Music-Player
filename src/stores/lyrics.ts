import { create } from "zustand";
import { api } from "../services/tauri";
import type { Lyrics, ProviderInfo } from "../types/lyrics";

interface LyricsStore {
  current: Lyrics | null;
  loading: boolean;
  error: string | null;
  trackPath: string | null;
  providers: ProviderInfo[];

  loadForTrack: (path: string, force?: boolean) => Promise<void>;
  refresh: () => Promise<void>;
  searchManual: (title: string, artist: string) => Promise<void>;
  clear: () => void;

  loadProviders: () => Promise<void>;
  toggleProvider: (id: string, enabled: boolean) => Promise<void>;
  reorderProviders: (ids: string[]) => Promise<void>;
  resetProviders: () => Promise<void>;
  clearCache: () => Promise<void>;
}

export const useLyrics = create<LyricsStore>((set, get) => ({
  current: null,
  loading: false,
  error: null,
  trackPath: null,
  providers: [],

  async loadForTrack(path, force = false) {
    set({ loading: true, error: null, trackPath: path });
    try {
      const lyrics = await api.lyricsFetch(path, force);
      set({ current: lyrics, loading: false });
    } catch (e) {
      set({ loading: false, error: String(e), current: null });
    }
  },

  async refresh() {
    const path = get().trackPath;
    if (path) await get().loadForTrack(path, true);
  },

  async searchManual(title, artist) {
    const path = get().trackPath;
    if (!path) return;
    set({ loading: true, error: null });
    try {
      const lyrics = await api.lyricsFetch(path, true, title, artist);
      set({ current: lyrics, loading: false });
    } catch (e) {
      set({ loading: false, error: String(e), current: null });
    }
  },

  clear() {
    set({ current: null, error: null, trackPath: null, loading: false });
  },

  async loadProviders() {
    set({ providers: await api.lyricsProvidersList() });
  },

  async toggleProvider(id, enabled) {
    await api.lyricsProvidersSetEnabled(id, enabled);
    await get().loadProviders();
  },

  async reorderProviders(ids) {
    await api.lyricsProvidersReorder(ids);
    await get().loadProviders();
  },

  async resetProviders() {
    const providers = await api.lyricsProvidersReset();
    set({ providers });
  },

  async clearCache() {
    await api.lyricsCacheClear();
  },
}));