import { useEffect } from "react";
import { BrowserRouter } from "react-router-dom";
import AppLayout from "../layouts/AppLayout";
import { applyTheme, watchSystemTheme } from "../theme/theme";
import { useTrackEvents } from "../hooks/useTrackEvents";
import { useDownloadEvents } from "../hooks/useDownloadEvents";
import { useDiscordEvents } from "../hooks/useDiscordEvents"
import { usePlayer } from "../stores/player";
import { useLyrics } from "../stores/lyrics";

export default function App() {
  useTrackEvents();
  useDownloadEvents();
  useDiscordEvents();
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

  return (
    <BrowserRouter>
      <AppLayout />
    </BrowserRouter>
  );
}