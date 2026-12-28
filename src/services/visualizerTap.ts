import { api } from "./tauri";

let activeCount = 0;

/**
 * Enable the audio tap. Call when a visualizer mounts.
 * Reference-counted so multiple visualizer components can coexist
 * (drawer + page). The tap stays on until the last one unmounts.
 */
export function acquireVisualizerTap() {
  activeCount++;
  if (activeCount === 1) {
    api.visualizerSetEnabled(true).catch(() => {});
  }
}

/**
 * Disable the audio tap. Call when a visualizer unmounts.
 * Only actually disables when the last visualizer is gone.
 */
export function releaseVisualizerTap() {
  activeCount = Math.max(0, activeCount - 1);
  if (activeCount === 0) {
    api.visualizerSetEnabled(false).catch(() => {});
  }
}
