import { create } from "zustand";
import { api } from "../services/tauri";
import type { DownloadRow } from "../types/downloads";

interface ProgressPayload {
  id: string;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  status: string;
}

interface DownloadsStore {
  items: DownloadRow[];
  speeds: Record<string, number>;

  load: () => Promise<void>;
  start: (url: string) => Promise<void>;
  pause: (id: string) => Promise<void>;
  resume: (id: string) => Promise<void>;
  cancel: (id: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  openFolder: (id: string) => Promise<void>;
  refreshOne: (id: string) => Promise<void>;
  applyProgress: (p: ProgressPayload) => void;
}

export const useDownloads = create<DownloadsStore>((set, get) => ({
  items: [],
  speeds: {},

  async load() {
    set({ items: await api.downloadList() });
  },

  async start(url) {
    await api.downloadStart(url);
    await get().load();
  },

  async pause(id) {
    await api.downloadPause(id);
    await get().refreshOne(id);
  },

  async resume(id) {
    await api.downloadResume(id);
    await get().refreshOne(id);
  },

  async cancel(id) {
    await api.downloadCancel(id);
    await get().refreshOne(id);
  },

  async remove(id) {
    await api.downloadRemove(id);
    set((s) => ({ items: s.items.filter((x) => x.id !== id) }));
  },

  async openFolder(id) {
    await api.downloadOpenFolder(id);
  },

  async refreshOne(id) {
    const row = await api.downloadGet(id);
    if (!row) return;
    set((s) => {
      const exists = s.items.some((x) => x.id === id);
      if (exists) {
        return { items: s.items.map((x) => (x.id === id ? row : x)) };
      }
      return { items: [row, ...s.items] };
    });
  },

  applyProgress(p) {
    set((s) => {
      const idx = s.items.findIndex((x) => x.id === p.id);
      if (idx < 0) {
        return { speeds: { ...s.speeds, [p.id]: p.speedBps } };
      }
      const next = [...s.items];
      next[idx] = {
        ...next[idx],
        downloadedBytes: p.downloadedBytes,
        sizeBytes: p.totalBytes ?? next[idx].sizeBytes,
        status: p.status as DownloadRow["status"],
      };
      return { items: next, speeds: { ...s.speeds, [p.id]: p.speedBps } };
    });
  },
}));