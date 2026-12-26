import { useState } from "react";
import { MdFormatQuote, MdMusicOff, MdRefresh, MdSearch } from "react-icons/md";
import { usePlayer } from "../stores/player";
import { useLyrics } from "../stores/lyrics";
import LyricsView from "../features/lyrics/LyricsView";

export default function LyricsPage() {
  const { current, positionMs } = usePlayer();
  const { current: lyrics, loading, error, refresh } = useLyrics();
  const [fontSize, setFontSize] = useState(24);
  const searchManual = useLyrics((s) => s.searchManual);
  const [manualMode, setManualMode] = useState(false);
  const [title, setTitle] = useState("");
  const [artist, setArtist] = useState("");

  if (!current) {
    return (
      <section>
        <h1>Lyrics</h1>
        <div className="lyrics-page-empty">
          <MdMusicOff size={64} className="lyrics-empty-icon" />
          <div className="lyrics-empty-title">No track playing</div>
          <div className="lyrics-empty-hint">
            Start playing a song to see lyrics here.
          </div>
        </div>
        <style>{`
          .lyrics-page-empty {
            display: flex; flex-direction: column;
            align-items: center; justify-content: center;
            padding: 64px 24px;
            text-align: center; gap: 8px;
          }
          .lyrics-empty-icon {
            color: var(--md-on-surface-variant);
            opacity: 0.4;
            margin-bottom: 4px;
          }
          .lyrics-empty-title { font-weight: 500; font-size: 1rem; }
          .lyrics-empty-hint {
            font-size: 13px;
            color: var(--md-on-surface-variant);
            max-width: 300px;
          }
        `}</style>
      </section>
    );
  }

  return (
    <section
      style={{ height: "100%", display: "flex", flexDirection: "column" }}
    >
      <header
        style={{
          display: "flex",
          gap: 12,
          alignItems: "center",
          marginBottom: 16,
        }}
      >
        <MdFormatQuote
          size={28}
          style={{ color: "var(--md-primary)", flexShrink: 0 }}
        />
        <div style={{ flex: 1, minWidth: 0 }}>
          <h1
            style={{
              margin: 0,
              overflow: "hidden",
              textOverflow: "ellipsis",
              whiteSpace: "nowrap",
            }}
          >
            {current.title ?? current.path.split("/").pop()}
          </h1>
          <div style={{ color: "var(--md-on-surface-variant)" }}>
            {current.artist ?? "Unknown"}
          </div>
        </div>
        {lyrics && (
          <div
            style={{
              fontSize: 12,
              color: "var(--md-on-surface-variant)",
              whiteSpace: "nowrap",
            }}
          >
            {lyrics.providerId} · {lyrics.syncType}
          </div>
        )}
        <input
          type="range"
          min={14}
          max={40}
          step={2}
          value={fontSize}
          onChange={(e) => setFontSize(Number(e.target.value))}
          title="Text size"
          style={{ width: 120 }}
        />
        <button
          onClick={() => refresh()}
          aria-label="Refresh lyrics"
          title="Refresh lyrics"
          style={{
            width: 36,
            height: 36,
            padding: 0,
            display: "inline-flex",
            alignItems: "center",
            justifyContent: "center",
            borderRadius: "50%",
          }}
        >
          <MdRefresh size={20} />
        </button>
      </header>

      <div style={{ flex: 1, overflow: "auto" }}>
        {loading && (
          <div className="lyrics-page-empty" style={{ height: "100%" }}>
            <div className="lyrics-spinner" aria-hidden />
            <div className="lyrics-empty-hint">Loading lyrics…</div>
          </div>
        )}
        {!loading && !lyrics && (
          <div className="lyrics-page-empty" style={{ height: "100%" }}>
            <MdFormatQuote size={64} className="lyrics-empty-icon" />
            <div className="lyrics-empty-title">No lyrics found</div>
            <div className="lyrics-empty-hint">
              {error ?? "No enabled provider returned a result."}
            </div>
            {!manualMode ? (
              <button
                onClick={() => {
                  setManualMode(true);
                  setTitle(current.title ?? "");
                  setArtist(current.artist ?? "");
                }}
                style={{
                  marginTop: 12,
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 6,
                  padding: "8px 16px",
                  borderRadius: 999,
                  background: "var(--md-primary-container)",
                  color: "var(--md-on-primary-container)",
                  fontWeight: 500,
                  fontSize: 13,
                }}
              >
                <MdSearch size={16} /> Search manually
              </button>
            ) : (
              <div style={{ display: "flex", gap: 8, marginTop: 16 }}>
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
        )}
        {lyrics && (
          <LyricsView
            lyrics={lyrics}
            positionMs={positionMs}
            fontSize={fontSize}
          />
        )}
      </div>

      <style>{`
        .lyrics-page-empty {
          display: flex; flex-direction: column;
          align-items: center; justify-content: center;
          padding: 64px 24px;
          text-align: center; gap: 8px;
        }
        .lyrics-empty-icon {
          color: var(--md-on-surface-variant);
          opacity: 0.4;
          margin-bottom: 4px;
        }
        .lyrics-empty-title { font-weight: 500; font-size: 1rem; }
        .lyrics-empty-hint {
          font-size: 13px;
          color: var(--md-on-surface-variant);
          max-width: 300px;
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
    </section>
  );
}
