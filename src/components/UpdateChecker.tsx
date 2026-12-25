import { useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";

type Status =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "up-to-date"; current: string }
  | { kind: "available"; current: string; update: Update }
  | { kind: "downloading"; version: string; downloaded: number; total?: number }
  | { kind: "installing"; version: string }
  | { kind: "ready-to-restart"; version: string }
  | { kind: "error"; message: string };

export default function UpdateChecker() {
  const [status, setStatus] = useState<Status>({ kind: "idle" });
  const [currentVersion, setCurrentVersion] = useState<string | null>(null);

  useEffect(() => {
    getVersion()
      .then(setCurrentVersion)
      .catch(() => {});
  }, []);

  async function checkForUpdates() {
    setStatus({ kind: "checking" });
    try {
      const update = await check();
      const current = (await getVersion()) ?? "0.0.0";
      if (update) {
        setStatus({ kind: "available", current, update });
      } else {
        setStatus({ kind: "up-to-date", current });
      }
    } catch (e) {
      setStatus({ kind: "error", message: String(e) });
    }
  }

  async function installUpdate(update: Update) {
    setStatus({ kind: "downloading", version: update.version, downloaded: 0 });
    try {
      let downloaded = 0;
      let total: number | undefined;
      await update.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            total = event.data.contentLength;
            break;
          case "Progress":
            downloaded += event.data.chunkLength;
            setStatus({
              kind: "downloading",
              version: update.version,
              downloaded,
              total,
            });
            break;
          case "Finished":
            setStatus({ kind: "installing", version: update.version });
            break;
        }
      });
      setStatus({ kind: "ready-to-restart", version: update.version });
    } catch (e) {
      setStatus({ kind: "error", message: String(e) });
    }
  }

  function restart() {
    relaunch();
  }

  const pct =
    status.kind === "downloading" && status.total && status.total > 0
      ? Math.min(100, (status.downloaded / status.total) * 100)
      : null;

  return (
    <div>
      <div
        style={{
          display: "flex",
          gap: 12,
          alignItems: "center",
          marginBottom: 12,
        }}
      >
        <span style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}>
          Current version:{" "}
          <strong style={{ color: "var(--md-on-surface)" }}>
            {currentVersion ?? "…"}
          </strong>
        </span>
        <button onClick={checkForUpdates} disabled={status.kind === "checking"}>
          {status.kind === "checking" ? "Checking…" : "Check for updates"}
        </button>
      </div>

      {status.kind === "up-to-date" && (
        <p style={{ fontSize: 13, color: "var(--md-primary)" }}>
          ✓ You're up to date.
        </p>
      )}

      {status.kind === "available" && (
        <div
          style={{
            padding: 12,
            borderRadius: 8,
            background: "var(--md-surface-variant)",
            marginBottom: 12,
          }}
        >
          <div style={{ marginBottom: 8 }}>
            <strong>Update available: v{status.update.version}</strong>
          </div>
          {status.update.body && (
            <div
              style={{
                fontSize: 13,
                color: "var(--md-on-surface-variant)",
                whiteSpace: "pre-wrap",
                marginBottom: 12,
              }}
            >
              {status.update.body}
            </div>
          )}
          <button onClick={() => installUpdate(status.update)}>
            Download & install
          </button>
        </div>
      )}

      {status.kind === "downloading" && (
        <div style={{ marginBottom: 12 }}>
          <div style={{ fontSize: 13, marginBottom: 6 }}>
            Downloading v{status.version}
            {status.total && (
              <>
                {" "}
                · {formatSize(status.downloaded)} / {formatSize(status.total)}
              </>
            )}
          </div>
          {pct !== null && (
            <div
              style={{
                height: 6,
                background: "var(--md-surface-variant)",
                borderRadius: 3,
                overflow: "hidden",
                maxWidth: 400,
              }}
            >
              <div
                style={{
                  height: "100%",
                  width: `${pct}%`,
                  background: "var(--md-primary)",
                  transition: "width 150ms",
                }}
              />
            </div>
          )}
        </div>
      )}

      {status.kind === "installing" && (
        <p style={{ fontSize: 13 }}>Installing v{status.version}…</p>
      )}

      {status.kind === "ready-to-restart" && (
        <div
          style={{
            display: "flex",
            gap: 8,
            alignItems: "center",
            marginBottom: 12,
          }}
        >
          <span style={{ fontSize: 13 }}>v{status.version} installed.</span>
          <button onClick={restart}>Restart now</button>
        </div>
      )}

      {status.kind === "error" && (
        <div
          style={{
            padding: "8px 12px",
            borderRadius: 8,
            background: "color-mix(in srgb, var(--md-error) 12%, transparent)",
            color: "var(--md-error)",
            fontSize: 13,
            marginBottom: 12,
          }}
        >
          {status.message}
        </div>
      )}
    </div>
  );
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}
