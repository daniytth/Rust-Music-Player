import { useEffect } from "react";
import { BrowserRouter } from "react-router-dom";
import AppLayout from "../layouts/AppLayout";
import { applyTheme, watchSystemTheme } from "../theme/theme";
import { useTrackEvents } from "../hooks/useTrackEvents";
import { useDownloadEvents } from "../hooks/useDownloadEvents";
import { useDiscordEvents } from "../hooks/useDiscordEvents";
import { useSleepTimerEvents } from "../hooks/useSleepTimerEvents";
import { usePlayer } from "../stores/player";
import { useLyrics } from "../stores/lyrics";

export default function App() {
  useTrackEvents();
  useDownloadEvents();
  useDiscordEvents();
  useSleepTimerEvents();
  const currentPath = usePlayer((s) => s.current?.path);

  useEffect(() => {
    applyTheme("system");
    return watchSystemTheme(() => applyTheme("system"));
  }, []);

  useEffect(() => {
    if (currentPath) {
      useLyrics.getState().loadForTrack(currentPath);
    } else {
      useLyrics.getState().clear();
    }
  }, [currentPath]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (!target) return;
      const tag = target.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (target.isContentEditable) return;

      const player = usePlayer.getState();

      if (e.code === "Space") {
        e.preventDefault();
        player.togglePause();
      } else if (e.code === "ArrowLeft") {
        e.preventDefault();
        const step = e.shiftKey ? 30_000 : 5_000;
        player.seek(Math.max(0, player.positionMs - step));
      } else if (e.code === "ArrowRight") {
        e.preventDefault();
        const step = e.shiftKey ? 30_000 : 5_000;
        player.seek(player.positionMs + step);
      }
    };

    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <BrowserRouter>
      <AppLayout />
    </BrowserRouter>
  );
}
