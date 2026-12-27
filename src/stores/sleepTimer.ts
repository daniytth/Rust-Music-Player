import { create } from "zustand";
import { api } from "../services/tauri";
import type { SleepTimerInfo, SleepTimerKind } from "../types/audio";

interface SleepTimerStore {
  info: SleepTimerInfo | null;

  load: () => Promise<void>;
  set: (kind: SleepTimerKind, minutes?: number) => Promise<void>;
  cancel: () => Promise<void>;
  onTick: (remainingSecs: number) => void;
  clear: () => void;
}

export const useSleepTimer = create<SleepTimerStore>((set) => ({
  info: null,

  async load() {
    const info = await api.sleepTimerGet();
    set({ info });
  },

  async set(kind, minutes) {
    await api.sleepTimerSet(kind, minutes);
    // Backend is source of truth — re-read.
    const info = await api.sleepTimerGet();
    set({ info });
  },

  async cancel() {
    await api.sleepTimerCancel();
    set({ info: null });
  },

  onTick(remainingSecs) {
    set((s) => {
      if (!s.info || s.info.kind !== "minutes") return s;
      return { info: { kind: "minutes", remaining_secs: remainingSecs } };
    });
  },

  clear() {
    set({ info: null });
  },
}));
