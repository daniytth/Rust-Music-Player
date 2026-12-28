import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  MdShuffle,
  MdSkipPrevious,
  MdPlayArrow,
  MdPause,
  MdSkipNext,
  MdRepeat,
  MdRepeatOne,
  MdQueueMusic,
  MdFormatQuote,
  MdClose,
  MdArrowUpward,
  MdArrowDownward,
  MdMusicNote,
  MdTimer,
  MdGraphicEq,
} from "react-icons/md";
import { usePlayer } from "../stores/player";
import { useSleepTimer } from "../stores/sleepTimer";
import { api } from "../services/tauri";
import CompactPanel from "../features/lyrics/CompactPanel";
import Visualizer from "./Visualizer";
import type { VisualizerStyle } from "../types/audio";

type DrawerMode = "none" | "queue" | "lyrics" | "visualizer";

function formatTimerRemaining(secs: number): string {
  if (secs >= 60) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${secs}s`;
}

export default function PlaybackBar() {
  const {
    current,
    playing,
    positionMs,
    volume,
    shuffle,
    repeat,
    speed,
    togglePause,
    seek,
    setVolume,
    next,
    previous,
    toggleShuffle,
    cycleRepeat,
    reorderQueue,
    tick,
    setSpeed,
    lastError,
    clearError,
  } = usePlayer();
  const {
    info: timerInfo,
    set: setTimer,
    cancel: cancelTimer,
  } = useSleepTimer();
  const [drawer, setDrawer] = useState<DrawerMode>("none");
  const [timerOpen, setTimerOpen] = useState(false);
  const [artworkUrl, setArtworkUrl] = useState<string | null>(null);

  useEffect(() => {
    const id = setInterval(tick, 500);
    return () => clearInterval(id);
  }, [tick]);

  useEffect(() => {
    if (!current) {
      setArtworkUrl(null);
      return;
    }
    let cancelled = false;
    api
      .ensureTrackArtwork(current.id)
      .then((path) => {
        if (cancelled) return;
        setArtworkUrl(path ? convertFileSrc(path) : null);
      })
      .catch(() => setArtworkUrl(null));
    return () => {
      cancelled = true;
    };
  }, [current?.id]);

  function toggleDrawer(mode: Exclude<DrawerMode, "none">) {
    setDrawer((curr) => (curr === mode ? "none" : mode));
  }

  return (
    <>
      <footer className="playback-bar">
        <div className="pb-info">
          <div className="pb-artwork">
            {artworkUrl ? (
              <img
                key={current?.id}
                src={artworkUrl}
                alt=""
                className="pb-artwork-img"
              />
            ) : (
              <MdMusicNote size={22} className="pb-artwork-placeholder" />
            )}
          </div>
          <div style={{ minWidth: 0 }}>
            <div className="pb-title">
              {current?.title ?? "—"}
              {speed !== 1 && (
                <button
                  onClick={() => setSpeed(1)}
                  title="Playback speed — click to reset to 1×"
                  style={{
                    marginLeft: 8,
                    padding: "1px 6px",
                    fontSize: "0.7em",
                    background: "var(--md-primary-container)",
                    color: "var(--md-on-primary-container)",
                    borderRadius: 4,
                  }}
                >
                  {speed.toFixed(2)}×
                </button>
              )}
            </div>
            <div className="pb-artist">{current?.artist ?? ""}</div>
          </div>
        </div>

        <div className="pb-controls">
          <button
            onClick={toggleShuffle}
            aria-label="Shuffle"
            title="Shuffle"
            style={{ opacity: shuffle ? 1 : 0.35 }}
          >
            <MdShuffle size={18} />
          </button>
          <button onClick={previous} aria-label="Previous" title="Previous">
            <MdSkipPrevious size={20} />
          </button>
          <button
            onClick={togglePause}
            aria-label={playing ? "Pause" : "Play"}
            title={playing ? "Pause" : "Play"}
          >
            {playing ? <MdPause size={20} /> : <MdPlayArrow size={20} />}
          </button>
          <button onClick={next} aria-label="Next" title="Next">
            <MdSkipNext size={20} />
          </button>
          <button
            onClick={cycleRepeat}
            aria-label="Repeat"
            title={`Repeat: ${repeat}`}
            style={{ opacity: repeat === "off" ? 0.35 : 1 }}
          >
            {repeat === "one" ? (
              <MdRepeatOne size={18} />
            ) : (
              <MdRepeat size={18} />
            )}
          </button>
        </div>

        <div className="pb-seek">
          <span>{format(positionMs)}</span>
          <input
            type="range"
            min={0}
            max={current?.duration_ms ?? 0}
            value={positionMs}
            onChange={(e) => seek(Number(e.target.value))}
          />
          <span>{format(current?.duration_ms ?? 0)}</span>
        </div>

        <div className="pb-actions">
          <input
            className="pb-volume"
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            onChange={(e) => setVolume(Number(e.target.value))}
          />

          {/* Sleep timer popover */}
          <div style={{ position: "relative" }}>
            <button
              onClick={() => setTimerOpen((o) => !o)}
              aria-label="Sleep timer"
              title={
                timerInfo
                  ? timerInfo.kind === "end-of-track"
                    ? "Sleep timer: end of track"
                    : `Sleep timer: ${formatTimerRemaining(timerInfo.remaining_secs)}`
                  : "Sleep timer"
              }
              style={{ color: timerInfo ? "var(--md-primary)" : undefined }}
            >
              <MdTimer size={18} />
            </button>

            {timerOpen && (
              <>
                <div
                  onClick={() => setTimerOpen(false)}
                  style={{ position: "fixed", inset: 0, zIndex: 90 }}
                />
                <div
                  style={{
                    position: "absolute",
                    bottom: "calc(100% + 8px)",
                    right: 0,
                    background: "var(--md-surface)",
                    border: "1px solid var(--md-surface-variant)",
                    borderRadius: "var(--md-radius-md)",
                    boxShadow: "var(--md-elev-3)",
                    padding: 6,
                    minWidth: 220,
                    zIndex: 100,
                  }}
                >
                  {timerInfo && (
                    <>
                      <div
                        style={{
                          padding: "8px 12px",
                          fontSize: 12,
                          color: "var(--md-on-surface-variant)",
                        }}
                      >
                        {timerInfo.kind === "end-of-track"
                          ? "Active: stop at end of track"
                          : `Active: ${formatTimerRemaining(timerInfo.remaining_secs)} remaining`}
                      </div>
                      <TimerItem
                        onClick={() => {
                          cancelTimer();
                          setTimerOpen(false);
                        }}
                      >
                        Cancel timer
                      </TimerItem>
                      <hr
                        style={{
                          border: "none",
                          borderTop: "1px solid var(--md-surface-variant)",
                          margin: "4px 0",
                        }}
                      />
                    </>
                  )}
                  <TimerItem
                    onClick={() => {
                      setTimer("end-of-track");
                      setTimerOpen(false);
                    }}
                  >
                    End of track
                  </TimerItem>
                  <TimerItem
                    onClick={() => {
                      setTimer("minutes", 5);
                      setTimerOpen(false);
                    }}
                  >
                    5 minutes
                  </TimerItem>
                  <TimerItem
                    onClick={() => {
                      setTimer("minutes", 15);
                      setTimerOpen(false);
                    }}
                  >
                    15 minutes
                  </TimerItem>
                  <TimerItem
                    onClick={() => {
                      setTimer("minutes", 30);
                      setTimerOpen(false);
                    }}
                  >
                    30 minutes
                  </TimerItem>
                  <TimerItem
                    onClick={() => {
                      setTimer("minutes", 60);
                      setTimerOpen(false);
                    }}
                  >
                    60 minutes
                  </TimerItem>
                </div>
              </>
            )}
          </div>

          <button
            onClick={() => toggleDrawer("visualizer")}
            aria-label="Visualizer"
            title="Visualizer"
            style={{
              color: drawer === "visualizer" ? "var(--md-primary)" : undefined,
            }}
          >
            <MdGraphicEq size={18} />
          </button>
          <button
            onClick={() => toggleDrawer("lyrics")}
            aria-label="Lyrics"
            title="Lyrics"
            style={{
              color: drawer === "lyrics" ? "var(--md-primary)" : undefined,
            }}
          >
            <MdFormatQuote size={18} />
          </button>
          <button
            onClick={() => toggleDrawer("queue")}
            aria-label="Queue"
            title="Queue"
            style={{
              color: drawer === "queue" ? "var(--md-primary)" : undefined,
            }}
          >
            <MdQueueMusic size={18} />
          </button>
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
            z-index: 40;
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
          .pb-artwork-placeholder { color: var(--md-on-surface-variant); }
          .pb-title { font: var(--md-type-title); overflow: hidden;
                      text-overflow: ellipsis; white-space: nowrap; }
          .pb-artist { color: var(--md-on-surface-variant); font: var(--md-type-label);
                       overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
          .pb-controls { display: flex; gap: 4px; justify-content: center; align-items: center; }
          .pb-actions { display: flex; align-items: center; gap: 4px; }
          .pb-seek { display: flex; align-items: center; gap: var(--md-space-2); }
          .pb-seek input { flex: 1; }
          .playback-bar button {
            display: inline-flex;
            align-items: center;
            justify-content: center;
            width: 36px;
            height: 36px;
            padding: 0;
            border-radius: 50%;
            color: var(--md-on-surface);
            flex-shrink: 0;
          }
          .playback-bar button:hover:not(:disabled) {
            background: color-mix(in srgb, currentColor 12%, transparent);
          }
          .playback-bar button:active:not(:disabled) {
            background: color-mix(in srgb, currentColor 20%, transparent);
          }
        `}</style>
      </footer>

      {drawer === "queue" && (
        <QueueDrawer
          onClose={() => setDrawer("none")}
          onReorder={reorderQueue}
        />
      )}

      {drawer === "lyrics" && (
        <aside className="side-panel">
          <header className="side-panel-header">
            <MdFormatQuote size={18} className="side-panel-icon" />
            <h2 className="side-panel-title">Lyrics</h2>
            <button
              className="side-panel-close"
              onClick={() => setDrawer("none")}
              aria-label="Close"
              title="Close"
            >
              <MdClose size={18} />
            </button>
          </header>
          <div className="side-panel-body">
            <CompactPanel />
          </div>
        </aside>
      )}

      {drawer === "visualizer" && (
        <VisualizerDrawer onClose={() => setDrawer("none")} />
      )}

      {lastError && (
        <div className="toast-error" role="alert">
          <span>{lastError}</span>
          <button onClick={clearError} aria-label="Dismiss" title="Dismiss">
            <MdClose size={18} />
          </button>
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
              color: inherit; width: 28px; height: 28px;
              display: inline-flex; align-items: center; justify-content: center;
              padding: 0; border-radius: 50%;
            }
            .toast-error button:hover { background: rgba(255,255,255,0.15); }
          `}</style>
        </div>
      )}

      <style>{`
        .side-panel {
          position: fixed;
          top: calc(var(--md-titlebar-height) + 8px);
          bottom: calc(84px + 8px);
          right: 12px;
          width: 380px;
          background: var(--md-surface);
          border: 1px solid var(--md-surface-variant);
          border-radius: var(--md-radius-lg);
          box-shadow: var(--md-elev-3);
          display: flex;
          flex-direction: column;
          overflow: hidden;
          z-index: 50;
          animation: side-panel-in 200ms var(--md-ease-standard);
        }
        @keyframes side-panel-in {
          from { opacity: 0; transform: translateX(12px); }
          to { opacity: 1; transform: translateX(0); }
        }
        .side-panel-header {
          display: flex;
          align-items: center;
          gap: 10px;
          padding: 12px 16px;
          border-bottom: 1px solid var(--md-surface-variant);
          flex-shrink: 0;
        }
        .side-panel-icon { color: var(--md-primary); flex-shrink: 0; }
        .side-panel-title { margin: 0; font: var(--md-type-title); flex: 1; }
        .side-panel-close {
          width: 32px; height: 32px; padding: 0;
          display: inline-flex; align-items: center; justify-content: center;
          border-radius: 50%;
          color: var(--md-on-surface-variant);
        }
        .side-panel-close:hover { background: var(--md-surface-variant); }
        .side-panel-body { flex: 1; overflow: hidden; min-height: 0; }
      `}</style>
    </>
  );
}

function TimerItem({
  onClick,
  children,
}: {
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      onClick={onClick}
      style={{
        display: "block",
        width: "100%",
        textAlign: "left",
        padding: "8px 12px",
        borderRadius: 6,
        fontSize: 14,
      }}
    >
      {children}
    </button>
  );
}

function VisualizerDrawer({ onClose }: { onClose: () => void }) {
  const [style, setStyle] = useState<VisualizerStyle>("bars");

  useEffect(() => {
    api
      .visualizerGetStyle()
      .then((s) => {
        if (s === "bars" || s === "waveform" || s === "mirror") {
          setStyle(s);
        }
      })
      .catch(() => {});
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
    <aside className="side-panel">
      <header className="side-panel-header">
        <MdGraphicEq size={18} className="side-panel-icon" />
        <h2 className="side-panel-title">Visualizer</h2>
        <button
          className="side-panel-close"
          onClick={onClose}
          aria-label="Close"
          title="Close"
        >
          <MdClose size={18} />
        </button>
      </header>

      <div
        style={{
          padding: "10px 16px",
          borderBottom: "1px solid var(--md-surface-variant)",
          display: "flex",
          gap: 4,
          flexShrink: 0,
        }}
      >
        {(["bars", "mirror", "waveform"] as VisualizerStyle[]).map((s) => (
          <button
            key={s}
            onClick={() => changeStyle(s)}
            style={{
              padding: "4px 12px",
              borderRadius: 999,
              fontSize: 12,
              background:
                style === s ? "var(--md-primary-container)" : "transparent",
              color:
                style === s
                  ? "var(--md-on-primary-container)"
                  : "var(--md-on-surface-variant)",
            }}
          >
            {s[0].toUpperCase() + s.slice(1)}
          </button>
        ))}
      </div>

      <div style={{ flex: 1, minHeight: 0, padding: 16 }}>
        <Visualizer style={style} />
      </div>
    </aside>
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
    <aside className="side-panel">
      <header className="side-panel-header">
        <MdQueueMusic size={18} className="side-panel-icon" />
        <h2 className="side-panel-title">Queue</h2>
        <button
          className="side-panel-close"
          onClick={onClose}
          aria-label="Close"
          title="Close"
        >
          <MdClose size={18} />
        </button>
      </header>
      <div
        className="side-panel-body"
        style={{ overflow: "auto", padding: 16 }}
      >
        <button onClick={clearQueue} style={{ marginBottom: 12 }}>
          Clear queue
        </button>
        {queue.length === 0 ? (
          <p
            style={{
              color: "var(--md-on-surface-variant)",
              fontSize: 13,
              textAlign: "center",
              padding: "32px 0",
            }}
          >
            The queue is empty.
          </p>
        ) : (
          <ol style={{ paddingLeft: 20, margin: 0 }}>
            {queue.map((t, i) => (
              <li
                key={t.id}
                style={{
                  padding: "4px 0",
                  fontWeight: i === index ? 600 : 400,
                  color: i === index ? "var(--md-primary)" : "inherit",
                  display: "flex",
                  alignItems: "center",
                  gap: 4,
                }}
              >
                <button
                  onClick={() => loadQueue(queue, i)}
                  style={{ flex: 1, textAlign: "left" }}
                >
                  {t.title ?? t.path.split("/").pop()} — {t.artist ?? "Unknown"}
                </button>
                <button
                  onClick={() => onReorder(i, i - 1)}
                  disabled={i === 0}
                  aria-label="Move up"
                  title="Move up"
                  style={{
                    width: 24,
                    height: 24,
                    padding: 0,
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    opacity: i === 0 ? 0.3 : 1,
                  }}
                >
                  <MdArrowUpward size={16} />
                </button>
                <button
                  onClick={() => onReorder(i, i + 1)}
                  disabled={i === queue.length - 1}
                  aria-label="Move down"
                  title="Move down"
                  style={{
                    width: 24,
                    height: 24,
                    padding: 0,
                    display: "inline-flex",
                    alignItems: "center",
                    justifyContent: "center",
                    opacity: i === queue.length - 1 ? 0.3 : 1,
                  }}
                >
                  <MdArrowDownward size={16} />
                </button>
              </li>
            ))}
          </ol>
        )}
      </div>
    </aside>
  );
}

function format(ms: number) {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
