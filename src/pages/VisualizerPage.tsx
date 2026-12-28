import { useEffect, useState } from "react";
import { MdGraphicEq, MdMusicOff } from "react-icons/md";
import { usePlayer } from "../stores/player";
import { api } from "../services/tauri";
import Visualizer from "../components/Visualizer";
import type { VisualizerStyle } from "../types/audio";

const STYLES: { value: VisualizerStyle; label: string }[] = [
  { value: "bars", label: "Bars" },
  { value: "mirror", label: "Mirror" },
  { value: "waveform", label: "Waveform" },
];

export default function VisualizerPage() {
  const { current, playing } = usePlayer();
  const [style, setStyle] = useState<VisualizerStyle>("bars");
  const [loadedStyle, setLoadedStyle] = useState(false);

  useEffect(() => {
    api
      .visualizerGetStyle()
      .then((s) => {
        if (s === "bars" || s === "waveform" || s === "mirror") {
          setStyle(s);
        }
        setLoadedStyle(true);
      })
      .catch(() => setLoadedStyle(true));
  }, []);

  async function changeStyle(next: VisualizerStyle) {
    setStyle(next);
    try {
      await api.visualizerSetStyle(next);
    } catch {
      /* silent */
    }
  }

  return (
    <section
      style={{ height: "100%", display: "flex", flexDirection: "column" }}
    >
      <header
        style={{
          display: "flex",
          alignItems: "center",
          gap: 16,
          marginBottom: 16,
          flexWrap: "wrap",
        }}
      >
        <MdGraphicEq
          size={28}
          style={{ color: "var(--md-primary)", flexShrink: 0 }}
        />
        <div style={{ flex: 1, minWidth: 0 }}>
          <h1 style={{ margin: 0 }}>Visualizer</h1>
          {current ? (
            <div
              style={{
                color: "var(--md-on-surface-variant)",
                fontSize: 13,
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
            >
              {current.title ?? "—"}
              {current.artist && <> · {current.artist}</>}
            </div>
          ) : (
            <div
              style={{ color: "var(--md-on-surface-variant)", fontSize: 13 }}
            >
              No track playing
            </div>
          )}
        </div>
        <div style={{ display: "flex", gap: 4 }}>
          {STYLES.map(({ value, label }) => (
            <button
              key={value}
              onClick={() => changeStyle(value)}
              style={{
                padding: "6px 14px",
                borderRadius: 999,
                fontSize: 13,
                background:
                  style === value
                    ? "var(--md-primary-container)"
                    : "transparent",
                color:
                  style === value
                    ? "var(--md-on-primary-container)"
                    : "var(--md-on-surface-variant)",
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </header>

      <div
        style={{
          flex: 1,
          minHeight: 0,
          background: "var(--md-surface-variant)",
          borderRadius: "var(--md-radius-lg)",
          position: "relative",
          overflow: "hidden",
        }}
      >
        {loadedStyle && <Visualizer style={style} />}

        {!current && (
          <div
            style={{
              position: "absolute",
              inset: 0,
              display: "flex",
              flexDirection: "column",
              alignItems: "center",
              justifyContent: "center",
              gap: 8,
              color: "var(--md-on-surface-variant)",
              pointerEvents: "none",
            }}
          >
            <MdMusicOff size={48} style={{ opacity: 0.4 }} />
            <div style={{ fontWeight: 500 }}>No track playing</div>
            <div style={{ fontSize: 13 }}>
              Start playing a song to see the visualizer.
            </div>
          </div>
        )}

        {current && !playing && (
          <div
            style={{
              position: "absolute",
              top: 12,
              right: 12,
              padding: "4px 10px",
              borderRadius: 999,
              background:
                "color-mix(in srgb, var(--md-surface) 85%, transparent)",
              color: "var(--md-on-surface-variant)",
              fontSize: 12,
              fontWeight: 500,
              pointerEvents: "none",
            }}
          >
            Paused
          </div>
        )}
      </div>
    </section>
  );
}
