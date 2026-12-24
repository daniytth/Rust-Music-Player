import { useEffect, useState } from "react";
import { useDownloads } from "../stores/downloads";
import type { DownloadRow } from "../types/downloads";

export default function DownloadsPage() {
  const { items, speeds, load, start, pause, resume, cancel, remove, openFolder } = useDownloads();
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => { load(); }, [load]);

  async function onAdd() {
    const u = url.trim();
    if (!u) return;
    setSubmitting(true);
    setError(null);
    try {
      await start(u);
      setUrl("");
    } catch (e) {
      setError(String(e));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section>
      <h1>Downloads</h1>

      <p style={{ color: "var(--md-on-surface-variant)" }}>
        Paste a direct HTTP/HTTPS URL, or a YouTube / YouTube Music URL if yt-dlp is installed.
        You are responsible for ensuring you have the right to download the content and that
        your use complies with each platform's terms of service and copyright law in your
        jurisdiction.
      </p>

      <div style={{ display: "flex", gap: 8, margin: "16px 0" }}>
        <input
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") onAdd(); }}
          placeholder="https://example.com/audio.mp3 or https://www.youtube.com/watch?v=…"
          style={{
            flex: 1, padding: "6px 10px", borderRadius: 8,
            border: "1px solid var(--md-outline)",
            background: "transparent", color: "inherit",
          }}
        />
        <button onClick={onAdd} disabled={submitting}>
          {submitting ? "Adding…" : "Download"}
        </button>
      </div>

      {error && <div style={{ color: "var(--md-error)", marginBottom: 12 }}>{error}</div>}

      <ul style={{ listStyle: "none", padding: 0 }}>
        {items.map((d) => (
          <DownloadItem
            key={d.id}
            d={d}
            speed={speeds[d.id] ?? 0}
            onPause={() => pause(d.id)}
            onResume={() => resume(d.id)}
            onCancel={() => cancel(d.id)}
            onRemove={() => remove(d.id)}
            onOpenFolder={() => openFolder(d.id)}
          />
        ))}
      </ul>

      {items.length === 0 && (
        <p style={{ color: "var(--md-on-surface-variant)" }}>No downloads yet.</p>
      )}
    </section>
  );
}

function DownloadItem(props: {
  d: DownloadRow;
  speed: number;
  onPause: () => void;
  onResume: () => void;
  onCancel: () => void;
  onRemove: () => void;
  onOpenFolder: () => void;
}) {
  const { d, speed } = props;
  const pct = d.sizeBytes && d.sizeBytes > 0
    ? Math.min(100, (d.downloadedBytes / d.sizeBytes) * 100)
    : 0;

  const canPause = d.status === "downloading" || d.status === "queued";
  const canResume = d.status === "paused" || d.status === "failed";
  const canCancel = d.status === "downloading" || d.status === "queued" || d.status === "paused";
  const canRemove =
    d.status === "completed" || d.status === "failed" ||
    d.status === "cancelled" || d.status === "paused";

  return (
    <li style={{ padding: "10px 0", borderBottom: "1px solid var(--md-surface-variant)" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <div style={{ flex: 1, minWidth: 0 }}>
          <div style={{ fontWeight: 500, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
            {d.filename || "(unknown filename)"}
          </div>
          <div style={{ fontSize: 12, color: "var(--md-on-surface-variant)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
            {d.url}
          </div>
        </div>

        <div style={{ fontSize: 13, minWidth: 140, textAlign: "right", color: "var(--md-on-surface-variant)" }}>
          {d.status === "downloading" && d.sizeBytes
            ? `${formatSize(d.downloadedBytes)} / ${formatSize(d.sizeBytes)} · ${formatSpeed(speed)}`
            : d.status === "completed"
            ? formatSize(d.downloadedBytes)
            : d.status}
        </div>
      </div>

      {d.status === "downloading" && (
        <div style={{
          height: 4, background: "var(--md-surface-variant)",
          borderRadius: 2, marginTop: 6, overflow: "hidden",
        }}>
          <div style={{
            height: "100%", width: `${pct}%`,
            background: "var(--md-primary)",
            transition: "width 200ms",
          }} />
        </div>
      )}

      {d.error && (
        <div style={{ fontSize: 12, color: "var(--md-error)", marginTop: 4 }}>
          {d.error}
        </div>
      )}

      <div style={{ display: "flex", gap: 6, marginTop: 6 }}>
        {canPause && <button onClick={props.onPause}>Pause</button>}
        {canResume && <button onClick={props.onResume}>{d.status === "failed" ? "Retry" : "Resume"}</button>}
        {canCancel && <button onClick={props.onCancel}>Cancel</button>}
        {canRemove && <button onClick={props.onRemove}>Remove</button>}
        {d.status === "completed" && (
          <button onClick={props.onOpenFolder}>Open folder</button>
        )}
      </div>
    </li>
  );
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatSpeed(bps: number): string {
  if (bps < 1024) return `${bps} B/s`;
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(1)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(1)} MB/s`;
}