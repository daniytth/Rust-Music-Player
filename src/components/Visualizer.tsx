import { useEffect, useRef } from "react";
import { api } from "../services/tauri";
import type { VisualizerStyle } from "../types/audio";

interface Props {
  style: VisualizerStyle;
}

export default function Visualizer({ style }: Props) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  // Enable the audio tap while mounted, disable on unmount
  useEffect(() => {
    api.visualizerSetEnabled(true).catch(() => {});
    return () => {
      api.visualizerSetEnabled(false).catch(() => {});
    };
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let stopped = false;

    const draw = (data: number[]) => {
      const dpr = window.devicePixelRatio || 1;
      const rect = canvas.getBoundingClientRect();
      const w = Math.max(1, rect.width);
      const h = Math.max(1, rect.height);

      if (
        canvas.width !== Math.round(w * dpr) ||
        canvas.height !== Math.round(h * dpr)
      ) {
        canvas.width = Math.round(w * dpr);
        canvas.height = Math.round(h * dpr);
      }

      const styles = getComputedStyle(document.documentElement);
      const primary =
        styles.getPropertyValue("--md-primary").trim() || "#D0BCFF";
      const surfaceVar =
        styles.getPropertyValue("--md-surface-variant").trim() || "#49454F";

      ctx.save();
      ctx.scale(dpr, dpr);
      ctx.clearRect(0, 0, w, h);

      if (data.length === 0) {
        ctx.restore();
        return;
      }

      if (style === "bars") {
        const n = data.length;
        const gap = 2;
        const barW = Math.max(1, (w - gap * (n - 1)) / n);
        ctx.fillStyle = primary;
        for (let i = 0; i < n; i++) {
          const v = Math.max(0, Math.min(1, data[i]));
          const barH = v * h;
          ctx.fillRect(i * (barW + gap), h - barH, barW, barH);
        }
      } else if (style === "mirror") {
        const n = data.length;
        const gap = 2;
        const barW = Math.max(1, (w - gap * (n - 1)) / n);
        const mid = h / 2;
        for (let i = 0; i < n; i++) {
          const v = Math.max(0, Math.min(1, data[i]));
          const barH = v * mid;
          // Gradient from primary at edges to surface-variant at center gives depth
          const grad = ctx.createLinearGradient(0, mid - barH, 0, mid + barH);
          grad.addColorStop(0, primary);
          grad.addColorStop(0.5, surfaceVar);
          grad.addColorStop(1, primary);
          ctx.fillStyle = grad;
          ctx.fillRect(i * (barW + gap), mid - barH, barW, barH * 2);
        }
      } else {
        // waveform
        const n = data.length;
        ctx.strokeStyle = primary;
        ctx.lineWidth = 2;
        ctx.lineJoin = "round";
        ctx.beginPath();
        // Center line baseline
        ctx.strokeStyle = surfaceVar;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, h / 2);
        ctx.lineTo(w, h / 2);
        ctx.stroke();

        ctx.strokeStyle = primary;
        ctx.lineWidth = 2;
        ctx.beginPath();
        for (let i = 0; i < n; i++) {
          const x = (i / (n - 1)) * w;
          const y = h / 2 - data[i] * (h / 2) * 0.9;
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.stroke();
      }

      ctx.restore();
    };

    const poll = async () => {
      if (stopped) return;
      try {
        const data =
          style === "waveform"
            ? await api.visualizerWaveform()
            : await api.visualizerSpectrum();
        if (!stopped) draw(data);
      } catch {
        /* swallow — will retry next tick */
      }
    };

    const interval = setInterval(poll, 33); // ~30 fps
    return () => {
      stopped = true;
      clearInterval(interval);
    };
  }, [style]);

  return (
    <canvas
      ref={canvasRef}
      style={{
        width: "100%",
        height: "100%",
        display: "block",
      }}
    />
  );
}
