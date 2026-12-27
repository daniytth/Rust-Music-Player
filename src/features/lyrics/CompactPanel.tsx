import { useState } from "react";
import { MdFormatQuote, MdMusicOff, MdRefresh, MdSearch } from "react-icons/md";
import { usePlayer } from "../../stores/player";
import { useLyrics } from "../../stores/lyrics";
import LyricsView from "./LyricsView";

export default function CompactPanel() {
  const { current, positionMs } = usePlayer();
  const { current: lyrics, loading, error, refresh } = useLyrics();
  const [manualMode, setManualMode] = useState(false);
  const [title, setTitle] = useState("");
  const [artist, setArtist] = useState("");
  const searchManual = useLyrics((s) => s.searchManual);

  const styles = (
    <style>{`
      .lyrics-compact-root {
        display: flex;
        flex-direction: column;
        height: 100%;
        width: 100%;
        min-height: 0;
      }
      .lyrics-panel {
        display: flex;
        flex-direction: column;
        height: 100%;
        min-height: 0;
      }
      .lyrics-panel-meta {
        display: flex;
        align-items: center;
        justify-content: space-between;
        padding: 8px 16px;
        border-bottom: 1px solid var(--md-surface-variant);
        font-size: 12px;
        color: var(--md-on-surface-variant);
        flex-shrink: 0;
      }
      .lyrics-icon-btn {
        width: 28px; height: 28px; padding: 0;
        display: inline-flex; align-items: center; justify-content: center;
        border-radius: 50%;
      }
      .lyrics-empty {
        flex: 1;
        min-height: 0;
        display: flex;
        flex-direction: column;
        align-items: center;
        justify-content: center;
        padding: 32px 24px;
        text-align: center;
        gap: 8px;
      }
      .lyrics-empty-icon {
        color: var(--md-on-surface-variant);
        opacity: 0.4;
        margin-bottom: 4px;
      }
      .lyrics-empty-title {
        font-weight: 500;
        font-size: 15px;
      }
      .lyrics-empty-hint {
        font-size: 13px;
        color: var(--md-on-surface-variant);
        max-width: 260px;
      }
      .lyrics-btn {
        margin-top: 12px;
        display: inline-flex; align-items: center; gap: 6px;
        padding: 8px 16px;
        border-radius: var(--md-radius-full);
        background: var(--md-primary-container);
        color: var(--md-on-primary-container);
        font-weight: 500;
        font-size: 13px;
      }
      .lyrics-btn:hover {
        background: color-mix(in srgb, var(--md-primary-container) 85%, black);
      }
      .lyrics-manual {
        display: flex; flex-direction: column; gap: 8px;
        margin-top: 12px;
        width: 100%; max-width: 260px;
      }
      .lyrics-manual input {
        padding: 8px 10px; border-radius: 8px;
        border: 1px solid var(--md-outline);
        background: var(--md-surface); color: var(--md-on-surface);
        width: 100%;
      }
      .lyrics-spinner {
        width: 32px; height: 32px;
        border: 3px solid var(--md-surface-variant);
        border-top-color: var(--md-primary);
        border-radius: 50%;
        animation: lyrics-spin 0.8s linear infinite;
      }
      @keyframes lyrics-spin { to { transform: rotate(360deg); } }
    `}</style>
  );

  if (!current) {
    return (
      <div className="lyrics-compact-root">
        <div className="lyrics-empty">
          <MdMusicOff size={48} className="lyrics-empty-icon" />
          <div className="lyrics-empty-title">No track playing</div>
          <div className="lyrics-empty-hint">
            Start playing a song to see lyrics here.
          </div>
        </div>
        {styles}
      </div>
    );
  }

  if (loading) {
    return (
      <div className="lyrics-compact-root">
        <div className="lyrics-empty">
          <div className="lyrics-spinner" aria-hidden />
          <div className="lyrics-empty-hint">Loading lyrics…</div>
        </div>
        {styles}
      </div>
    );
  }

  if (!lyrics) {
    return (
      <div className="lyrics-compact-root">
        <div className="lyrics-empty">
          <MdFormatQuote size={48} className="lyrics-empty-icon" />
          <div className="lyrics-empty-title">No lyrics found</div>
          <div className="lyrics-empty-hint">
            {error ?? "No enabled provider returned a result."}
          </div>
          {!manualMode ? (
            <button
              className="lyrics-btn"
              onClick={() => {
                setManualMode(true);
                setTitle(current.title ?? "");
                setArtist(current.artist ?? "");
              }}
            >
              <MdSearch size={16} /> Search manually
            </button>
          ) : (
            <div className="lyrics-manual">
              <input
                placeholder="Title"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
              <input
                placeholder="Artist"
                value={artist}
                onChange={(e) => setArtist(e.target.value)}
              />
              <button
                className="lyrics-btn"
                onClick={() => {
                  searchManual(title, artist);
                  setManualMode(false);
                }}
              >
                Search
              </button>
            </div>
          )}
        </div>
        {styles}
      </div>
    );
  }

  return (
    <div className="lyrics-compact-root">
      <div className="lyrics-panel">
        <div className="lyrics-panel-meta">
          <span>
            {lyrics.providerId} · {lyrics.syncType}
          </span>
          <button
            className="lyrics-icon-btn"
            onClick={() => refresh()}
            aria-label="Refresh lyrics"
            title="Refresh lyrics"
          >
            <MdRefresh size={16} />
          </button>
        </div>
        <LyricsView
          lyrics={lyrics}
          positionMs={positionMs}
          fontSize={16}
          compact
        />
      </div>
      {styles}
    </div>
  );
}
