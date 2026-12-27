import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { useSleepTimer } from "../stores/sleepTimer";

export function useSleepTimerEvents() {
  useEffect(() => {
    const unTick = listen<number>("sleep-timer:tick", (e) => {
      useSleepTimer.getState().onTick(e.payload);
    });
    const unTriggered = listen("sleep-timer:triggered", () => {
      useSleepTimer.getState().clear();
    });
    return () => {
      unTick.then((f) => f());
      unTriggered.then((f) => f());
    };
  }, []);
}
