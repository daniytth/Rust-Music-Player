import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { usePlayer } from "../stores/player";
import { api } from "../services/tauri";
import CompactPanel from "../features/lyrics/CompactPanel";

export default function PlaybackBar() {
  const {
    current, playing, positionMs, volume, shuffle, repeat,
    togglePause, stop, seek, setVolume, next, previous,
    toggleShuffle, cycleRepeat, reorderQueue, tick,
    lastError, clearError,
  } = usePlayer();
  const [queueOpen, setQueueOpen] = useState(false);
  const [lyricsOpen, setLyricsOpen] = useState(false);
  const [artworkUrl, setArtworkUrl] = useState<string | null>(null);

  useEffect(() => {
    const id = setInterval(tick, 500);
    return () => clearInterval(id);
  }, [tick]);

  // Fetch artwork whenever the current track changes
  useEffect(() => {
    if (!current) { setArtworkUrl(null); return; }
    let cancelled = false;
    api.ensureTrackArtwork(current.id).then(path => {
      if (cancelled) return;
      setArtworkUrl(path ? convertFileSrc(path) : null);
    }).catch(() => setArtworkUrl(null));
    return () => { cancelled = true; };
  }, [current?.id]);

  const repeatIcon = repeat === "one" ? "🔂" : "🔁";
  const repeatOpacity = repeat === "off" ? 0.35 : 1;

  return (
    <>
      <footer className="playback-bar">
        <div className="pb-info">
          <div className="pb-artwork">
            {artworkUrl
              ? <img key={current?.id} src={artworkUrl} alt="" className="pb-artwork-img" />
              : <div className="pb-artwork-placeholder">♪</div>}
          </div>
          <div style={{ minWidth: 0 }}>
            <div className="pb-title">{current?.title ?? "—"}</div>
            <div className="pb-artist">{current?.artist ?? ""}</div>
          </div>
        </div>

        <div className="pb-controls">
          <button onClick={toggleShuffle} aria-label="Shuffle"
                  style={{ opacity: shuffle ? 1 : 0.35 }}>🔀</button>
          <button onClick={previous} aria-label="Previous">⏮</button>
          <button onClick={togglePause} aria-label={playing ? "Pause" : "Play"}>
            {playing ? "⏸" : "▶"}
          </button>
          <button onClick={next} aria-label="Next">⏭</button>
          <button onClick={cycleRepeat} aria-label="Repeat"
                  style={{ opacity: repeatOpacity }}>{repeatIcon}</button>
        </div>

        <div className="pb-seek">
          <span>{format(positionMs)}</span>
          <input type="range" min={0} max={current?.duration_ms ?? 0}
                 value={positionMs}
                 onChange={e => seek(Number(e.target.value))} />
          <span>{format(current?.duration_ms ?? 0)}</span>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <input className="pb-volume" type="range" min={0} max={1} step={0.01}
                 value={volume} onChange={e => setVolume(Number(e.target.value))} />
          <button onClick={() => setLyricsOpen(o => !o)} aria-label="Lyrics">🎤</button>
          <button onClick={() => setQueueOpen(o => !o)} aria-label="Queue">☰</button>
          <button onClick={stop} aria-label="Stop">⏹</button>
        </div>

        <style>{`
          .playback-bar {
            grid-area: bar;
            display: grid;
            grid-template-columns: 1.2fr 1.5fr 2fr 1fr;
            align-items: center;
            gap: var(--md-space-4);
            padding: 0 var(--md-space-4);
            border-top: 1px solid var(--md-surface-variant);
            background: var(--md-surface);
          }
          .pb-info { display: flex; align-items: center; gap: 12px; min-width: 0; }
          .pb-artwork {
            width: 52px; height: 52px; border-radius: 8px;
            overflow: hidden; flex: 0 0 52px;
            background: var(--md-surface-variant);
            display: flex; align-items: center; justify-content: center;
          }
          .pb-artwork-img {
            width: 100%; height: 100%; object-fit: cover;
            animation: pb-art-fade var(--md-dur-medium) var(--md-ease-standard);
          }
          @keyframes pb-art-fade {
            from { opacity: 0; transform: scale(0.9); }
            to { opacity: 1; transform: scale(1); }
          }
          .pb-artwork-placeholder {
            font-size: 22px; color: var(--md-on-surface-variant);
          }
          .pb-title  { font: var(--md-type-title); overflow: hidden;
                       text-overflow: ellipsis; white-space: nowrap; }
          .pb-artist { color: var(--md-on-surface-variant); font: var(--md-type-label);
                       overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
          .pb-controls { display: flex; gap: var(--md-space-2); justify-content: center; }
          .pb-seek { display: flex; align-items: center; gap: var(--md-space-2); }
          .pb-seek input { flex: 1; }
        `}</style>
      </footer>

      {queueOpen && <QueueDrawer onClose={() => setQueueOpen(false)} onReorder={reorderQueue} />}

      {lyricsOpen && (
        <aside style={{
          position: "fixed", right: 0, top: 0, bottom: 84, width: 360,
          background: "var(--md-surface-variant)", padding: 0,
          boxShadow: "var(--md-elev-3)", display: "flex", flexDirection: "column",
        }}>
          <div style={{
            display: "flex", justifyContent: "space-between", alignItems: "center",
            padding: 12, borderBottom: "1px solid var(--md-surface-variant)",
          }}>
            <h2 style={{ margin: 0, fontSize: "1rem" }}>Lyrics</h2>
            <button onClick={() => setLyricsOpen(false)} aria-label="Close">✕</button>
          </div>
          <div style={{ flex: 1, overflow: "hidden" }}>
            <CompactPanel />
          </div>
        </aside>
      )}

      {lastError && (
        <div className="toast-error" role="alert">
          <span>{lastError}</span>
          <button onClick={clearError} aria-label="Dismiss">✕</button>
          <style>{`
            .toast-error {
              position: fixed; bottom: 100px; right: 16px;
              background: var(--md-error); color: var(--md-on-error);
              padding: 10px 14px; border-radius: 8px;
              display: flex; align-items: center; gap: 12px;
              max-width: 480px;
              box-shadow: var(--md-elev-3);
              font-size: 14px;
              z-index: 100;
            }
            .toast-error button {
              color: inherit; font-weight: 600;
            }
          `}</style>
        </div>
      )}
    </>
  );
}

function QueueDrawer({
  onClose,
  onReorder,
}: {
  onClose: () => void;
  onReorder: (from: number, to: number) => void;
}) {
  const { queue, index, loadQueue, clearQueue } = usePlayer();
  return (
    <aside style={{
      position: "fixed", right: 0, top: 0, bottom: 84, width: 340,
      background: "var(--md-surface-variant)", padding: 16,
      overflow: "auto", boxShadow: "var(--md-elev-3)",
    }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
        <h2 style={{ margin: 0 }}>Queue</h2>
        <button onClick={onClose} aria-label="Close">✕</button>
      </div>
      <button onClick={clearQueue} style={{ margin: "8px 0" }}>Clear queue</button>
      <ol style={{ paddingLeft: 20 }}>
        {queue.map((t, i) => (
          <li key={t.id} style={{
            padding: "4px 0",
            fontWeight: i === index ? 600 : 400,
            color: i === index ? "var(--md-primary)" : "inherit",
            display: "flex", alignItems: "center", gap: 4,
          }}>
            <button onClick={() => loadQueue(queue, i)}
                    style={{ flex: 1, textAlign: "left" }}>
              {t.title ?? t.path.split("/").pop()} — {t.artist ?? "Unknown"}
            </button>
            <button onClick={() => onReorder(i, i - 1)} disabled={i === 0}
                    aria-label="Move up" style={{ opacity: i === 0 ? 0.3 : 1 }}>↑</button>
            <button onClick={() => onReorder(i, i + 1)}
                    disabled={i === queue.length - 1}
                    aria-label="Move down"
                    style={{ opacity: i === queue.length - 1 ? 0.3 : 1 }}>↓</button>
          </li>
        ))}
      </ol>
    </aside>
  );
}

function format(ms: number) {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}