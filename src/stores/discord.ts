import { create } from "zustand";
import { api } from "../services/tauri";
import type { DiscordConfig, DiscordStatus } from "../types/discord";

interface DiscordStore {
  config: DiscordConfig | null;
  status: DiscordStatus;

  loadConfig: () => Promise<void>;
  saveConfig: (cfg: DiscordConfig) => Promise<void>;
  loadStatus: () => Promise<void>;
  setStatus: (s: DiscordStatus) => void;
}

export const useDiscord = create<DiscordStore>((set) => ({
  config: null,
  status: { connected: false, username: null, error: null },

  async loadConfig() {
    set({ config: await api.discordGetConfig() });
  },

  async saveConfig(cfg) {
    await api.discordSetConfig(cfg);
    set({ config: cfg });
  },

  async loadStatus() {
    set({ status: await api.discordGetStatus() });
  },

  setStatus(s) {
    set({ status: s });
  },
}));