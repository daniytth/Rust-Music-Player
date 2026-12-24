import { useState } from "react";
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
    return <section><h1>Lyrics</h1><p>No track playing.</p></section>;
  }

  return (
    <section style={{ height: "100%", display: "flex", flexDirection: "column" }}>
      <header style={{ display: "flex", gap: 12, alignItems: "center", marginBottom: 16 }}>
        <div style={{ flex: 1 }}>
          <h1 style={{ margin: 0 }}>{current.title ?? current.path.split("/").pop()}</h1>
          <div style={{ color: "var(--md-on-surface-variant)" }}>{current.artist ?? "Unknown"}</div>
        </div>
        {lyrics && (
          <div style={{ fontSize: 12, color: "var(--md-on-surface-variant)" }}>
            {lyrics.providerId} · {lyrics.syncType}
          </div>
        )}
        <input
          type="range" min={14} max={40} step={2}
          value={fontSize} onChange={(e) => setFontSize(Number(e.target.value))}
          title="Text size"
          style={{ width: 120 }}
        />
        <button onClick={() => refresh()}>Refresh</button>
      </header>

      <div style={{ flex: 1, overflow: "auto" }}>
        {loading && <div>Loading lyrics…</div>}
        {!loading && !lyrics && (
          <div>
            <p>No lyrics found.</p>
            <p style={{ color: "var(--md-on-surface-variant)" }}>{error}</p>
            {!manualMode ? (
              <button onClick={() => { setManualMode(true); setTitle(current.title ?? ""); setArtist(current.artist ?? ""); }}>
                Search manually
              </button>
            ) : (
              <div style={{ display: "flex", gap: 8, marginTop: 12 }}>
                <input placeholder="Title" value={title} onChange={(e) => setTitle(e.target.value)} />
                <input placeholder="Artist" value={artist} onChange={(e) => setArtist(e.target.value)} />
                <button onClick={() => { searchManual(title, artist); setManualMode(false); }}>Search</button>
              </div>
            )}
          </div>
        )}
        {lyrics && (
          <LyricsView lyrics={lyrics} positionMs={positionMs} fontSize={fontSize} />
        )}
      </div>
    </section>
  );
}