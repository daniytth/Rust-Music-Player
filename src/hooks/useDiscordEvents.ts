import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { useDiscord } from "../stores/discord";
import type { DiscordStatus } from "../types/discord";

export function useDiscordEvents() {
  useEffect(() => {
    const unlisten = listen<DiscordStatus>("discord:status", (e) => {
      useDiscord.getState().setStatus(e.payload);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);
}