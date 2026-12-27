import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { usePlayer } from "../stores/player";

interface TrackChanged {
  path: string;
  index: number;
  track_id: string | null;
}

export function useTrackEvents() {
  useEffect(() => {
    // v1.5.0: load persisted playback options (speed, ReplayGain) once at startup.
    usePlayer
      .getState()
      .loadPlaybackOptions()
      .catch(() => {});

    const unlistenTrack = listen<TrackChanged>("player:track-changed", (e) => {
      usePlayer
        .getState()
        .syncFromBackend(e.payload.path, e.payload.index, null);
    });
    // Emitted by the sleep timer (both EOT and minutes-expiry).
    const unlistenStop = listen("player:stopped", () => {
      usePlayer.getState().syncStoppedFromBackend();
    });
    return () => {
      unlistenTrack.then((f) => f());
      unlistenStop.then((f) => f());
    };
  }, []);
}
