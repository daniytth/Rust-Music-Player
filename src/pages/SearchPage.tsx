import { useEffect, useState } from "react";
import { api } from "../services/tauri";
import type { SearchKind, SearchResult } from "../types/online";

export default function SearchPage() {
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<SearchKind>("video");
  const [results, setResults] = useState<SearchResult[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [usingApi, setUsingApi] = useState<boolean | null>(null);

  useEffect(() => {
    api.youtubeGetApiKey().then((k) => setUsingApi(!!k && k.length > 0));
  }, []);

  async function doSearch() {
    const q = query.trim();
    if (!q) return;
    setLoading(true);
    setError(null);
    try {
      setResults(await api.youtubeSearch(q, kind));
    } catch (e) {
      setError(String(e));
      setResults([]);
    } finally {
      setLoading(false);
    }
  }

  return (
    <section>
      <h1>Search</h1>

      <div style={{ display: "flex", gap: 8, margin: "16px 0" }}>
        <select
          value={kind}
          onChange={(e) => setKind(e.target.value as SearchKind)}
          style={{
            padding: "6px 10px",
            borderRadius: 8,
            border: "1px solid var(--md-outline)",
            background: "transparent",
            color: "inherit",
          }}
        >
          <option value="video">Songs / Videos</option>
          <option value="channel">Artists / Channels</option>
          <option value="playlist">Playlists</option>
        </select>
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") doSearch(); }}
          placeholder="Search YouTube…"
          style={{
            flex: 1,
            padding: "6px 10px",
            borderRadius: 8,
            border: "1px solid var(--md-outline)",
            background: "transparent",
            color: "inherit",
          }}
        />
        <button onClick={doSearch} disabled={loading}>
          {loading ? "Searching…" : "Search"}
        </button>
      </div>

      {usingApi === false && (
        <p style={{ fontSize: 13, color: "var(--md-on-surface-variant)", margin: "0 0 12px" }}>
          Using HTML scraping (no API key configured). This is free but may stop
          working if YouTube changes their page structure. For reliable search,
          add a YouTube Data API key in Settings.
        </p>
      )}

      {error && (
        <div style={{ color: "var(--md-error)", marginBottom: 12 }}>{error}</div>
      )}

      <ul style={{ listStyle: "none", padding: 0 }}>
        {results.map((r) => (
          <li
            key={r.id}
            style={{
              display: "flex",
              gap: 12,
              padding: "8px 0",
              alignItems: "center",
              borderBottom: "1px solid var(--md-surface-variant)",
            }}
          >
            {r.thumbnailUrl && (
              <img
                src={r.thumbnailUrl}
                alt=""
                style={{ width: 96, height: 54, objectFit: "cover", borderRadius: 8 }}
              />
            )}
            <div style={{ flex: 1 }}>
              <div style={{ fontWeight: 500 }}>{r.title}</div>
              {r.channelTitle && (
                <div style={{ color: "var(--md-on-surface-variant)", fontSize: 13 }}>
                  {r.channelTitle}
                </div>
              )}
            </div>
            <button onClick={() => api.openExternalUrl(r.sourceUrl)}>
              Open
            </button>
          </li>
        ))}
      </ul>

      {!loading && results.length === 0 && query.trim() !== "" && !error && (
        <p style={{ color: "var(--md-on-surface-variant)" }}>No results.</p>
      )}
    </section>
  );
}