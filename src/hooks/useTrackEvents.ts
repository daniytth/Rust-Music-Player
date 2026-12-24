import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { usePlayer } from "../stores/player";

interface TrackChanged { path: string; index: number; track_id: string | null; }

export function useTrackEvents() {
  useEffect(() => {
    const unlisten = listen<TrackChanged>("player:track-changed", e => {
      usePlayer.getState().syncFromBackend(e.payload.path, e.payload.index, null);
    });
    return () => { unlisten.then(f => f()); };
  }, []);
}