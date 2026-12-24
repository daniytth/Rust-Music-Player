import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { useDownloads } from "../stores/downloads";

interface ProgressPayload {
  id: string;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  status: string;
}

export function useDownloadEvents() {
  useEffect(() => {
    const unProgress = listen<ProgressPayload>("download:progress", (e) => {
      useDownloads.getState().applyProgress(e.payload);
    });
    const unStatus = listen<ProgressPayload>("download:status", (e) => {
      useDownloads.getState().refreshOne(e.payload.id);
      const st = e.payload.status;
      if (st !== "downloading") {
        const speeds = { ...useDownloads.getState().speeds };
        delete speeds[e.payload.id];
        useDownloads.setState({ speeds });
      }
    });
    return () => {
      unProgress.then((f) => f());
      unStatus.then((f) => f());
    };
  }, []);
}