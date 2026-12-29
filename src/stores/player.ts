import { create } from "zustand";
import { api } from "../services/tauri";
import type { RepeatMode, RgMode, TrackRow } from "../types/audio";

interface PlayerStore {
  queue: TrackRow[];
  index: number;
  current: TrackRow | null;
  playing: boolean;
  positionMs: number;
  volume: number;
  shuffle: boolean;
  repeat: RepeatMode;
  speed: number;
  replaygainMode: RgMode;
  crossfadeSecs: number;
  fadeSkipOnTranscode: boolean;
  lastError: string | null;

  loadQueue: (tracks: TrackRow[], start: number) => Promise<void>;
  next: () => Promise<void>;
  previous: () => Promise<void>;
  togglePause: () => Promise<void>;
  stop: () => Promise<void>;
  seek: (ms: number) => Promise<void>;
  setVolume: (v: number) => Promise<void>;
  toggleShuffle: () => Promise<void>;
  cycleRepeat: () => Promise<void>;
  clearQueue: () => Promise<void>;
  reorderQueue: (from: number, to: number) => Promise<void>;
  syncFromBackend: (
    path: string,
    index: number,
    track?: TrackRow | null,
  ) => void;
  syncStoppedFromBackend: () => void;
  tick: () => Promise<void>;
  clearError: () => void;

  loadPlaybackOptions: () => Promise<void>;
  setSpeed: (speed: number) => Promise<void>;
  setReplaygainMode: (mode: RgMode) => Promise<void>;
  setCrossfadeSecs: (secs: number) => Promise<void>;
  setFadeSkipOnTranscode: (on: boolean) => Promise<void>;
}

export const usePlayer = create<PlayerStore>((set, get) => ({
  queue: [],
  index: 0,
  current: null,
  playing: false,
  positionMs: 0,
  volume: 1,
  shuffle: false,
  repeat: "off",
  speed: 1,
  replaygainMode: "off",
  crossfadeSecs: 0,
  fadeSkipOnTranscode: true,
  lastError: null,

  async loadQueue(tracks, start) {
    try {
      set({ queue: tracks, index: start, lastError: null });
      const t = tracks[start];
      if (!t) return;
      await api.playTrack(
        t.path,
        tracks.map((x) => x.path),
        start,
      );
      set({ current: t, playing: true, positionMs: 0 });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async next() {
    try {
      const t = await api.playNext();
      if (t) {
        const idx = get().queue.findIndex((q) => q.path === t.path);
        set({
          current: t,
          index: idx >= 0 ? idx : get().index,
          playing: true,
          positionMs: 0,
        });
      }
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async previous() {
    try {
      const t = await api.playPrevious();
      if (t) {
        const idx = get().queue.findIndex((q) => q.path === t.path);
        set({
          current: t,
          index: idx >= 0 ? idx : get().index,
          playing: true,
          positionMs: 0,
        });
      }
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async togglePause() {
    try {
      await api.togglePause();
      set({ playing: !get().playing });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async stop() {
    try {
      await api.stop();
      set({ playing: false, positionMs: 0 });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async seek(ms) {
    try {
      await api.seek(ms);
      set({ positionMs: ms });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async setVolume(v) {
    try {
      await api.setVolume(v);
      set({ volume: v });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async toggleShuffle() {
    try {
      const next = !get().shuffle;
      await api.setShuffle(next);
      set({ shuffle: next });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async cycleRepeat() {
    try {
      const order: RepeatMode[] = ["off", "all", "one"];
      const next = order[(order.indexOf(get().repeat) + 1) % order.length];
      await api.setRepeat(next);
      set({ repeat: next });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async clearQueue() {
    try {
      await api.clearQueue();
      set({ queue: [], index: 0, current: null, playing: false });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async reorderQueue(from, to) {
    const { queue, index } = get();
    if (from === to) return;
    if (from < 0 || to < 0 || from >= queue.length || to >= queue.length)
      return;
    try {
      const next = [...queue];
      const [moved] = next.splice(from, 1);
      next.splice(to, 0, moved);
      const currentId = queue[index]?.id;
      const newIndex = next.findIndex((t) => t.id === currentId);
      const safeIndex = newIndex >= 0 ? newIndex : index;
      set({ queue: next, index: safeIndex });
      await api.setQueueOnly(
        next.map((t) => t.path),
        safeIndex,
      );
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  syncFromBackend(path, index, track) {
    set((state) => ({
      index,
      current: track ?? state.queue[index] ?? null,
      playing: true,
      positionMs: 0,
    }));
  },

  syncStoppedFromBackend() {
    set({ playing: false });
  },

  async tick() {
    try {
      const pos = await api.getPosition();
      set({ positionMs: pos });
    } catch {
      /* silent — periodic poll */
    }
  },

  clearError() {
    set({ lastError: null });
  },

  async loadPlaybackOptions() {
    const opts = await api.getPlaybackOptions();
    set({
      speed: opts.speed,
      replaygainMode: opts.replaygainMode,
      crossfadeSecs: opts.crossfadeSecs,
      fadeSkipOnTranscode: opts.fadeSkipOnTranscode,
    });
  },

  async setSpeed(speed) {
    try {
      const applied = await api.setPlaybackSpeed(speed);
      set({ speed: applied });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async setReplaygainMode(mode) {
    try {
      await api.setReplaygainMode(mode);
      set({ replaygainMode: mode });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async setCrossfadeSecs(secs) {
    try {
      await api.setCrossfadeSecs(secs);
      set({ crossfadeSecs: secs });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },

  async setFadeSkipOnTranscode(on) {
    try {
      await api.setFadeSkipOnTranscode(on);
      set({ fadeSkipOnTranscode: on });
    } catch (e) {
      set({ lastError: String(e) });
    }
  },
}));
