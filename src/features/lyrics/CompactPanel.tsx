import { useState } from "react";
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

  if (!current) return <div className="lyrics-panel-empty">No track playing.</div>;

  if (loading) return <div className="lyrics-panel-loading">Loading lyrics…</div>;

  if (!lyrics) {
    return (
      <div className="lyrics-panel-empty">
        <div>No lyrics found.</div>
        <div className="lyrics-hint">{error ?? "No enabled provider returned a result."}</div>
        {!manualMode ? (
          <button onClick={() => { setManualMode(true); setTitle(current.title ?? ""); setArtist(current.artist ?? ""); }}>
            Search manually
          </button>
        ) : (
          <div className="lyrics-manual">
            <input placeholder="Title" value={title} onChange={(e) => setTitle(e.target.value)} />
            <input placeholder="Artist" value={artist} onChange={(e) => setArtist(e.target.value)} />
            <button onClick={() => { searchManual(title, artist); setManualMode(false); }}>Search</button>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="lyrics-panel">
      <div className="lyrics-panel-header">
        <span>{lyrics.providerId} · {lyrics.syncType}</span>
        <button onClick={() => refresh()}>Refresh</button>
      </div>
      <LyricsView lyrics={lyrics} positionMs={positionMs} fontSize={16} compact />
      <style>{`
        .lyrics-panel {
          display: flex;
          flex-direction: column;
          height: 100%;
        }
        .lyrics-panel-header {
          display: flex;
          justify-content: space-between;
          align-items: center;
          padding: 8px 12px;
          border-bottom: 1px solid var(--md-surface-variant);
          font-size: 0.75rem;
          color: var(--md-on-surface-variant);
        }
        .lyrics-panel-empty, .lyrics-panel-loading {
          padding: 16px;
          color: var(--md-on-surface-variant);
          text-align: center;
        }
        .lyrics-hint { font-size: 0.75rem; margin: 8px 0; opacity: 0.7; }
        .lyrics-manual {
          display: flex; flex-direction: column; gap: 8px; margin-top: 12px;
        }
        .lyrics-manual input {
          padding: 6px 10px; border-radius: 8px;
          border: 1px solid var(--md-outline);
          background: transparent; color: inherit;
        }
      `}</style>
    </div>
  );
}