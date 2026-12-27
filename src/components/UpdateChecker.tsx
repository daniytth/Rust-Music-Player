import { useEffect, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { getVersion } from "@tauri-apps/api/app";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import { api } from "../services/tauri";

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
            padding: 16,
            borderRadius: 12,
            background: "var(--md-surface-variant)",
            marginBottom: 12,
          }}
        >
          <div style={{ marginBottom: 12, fontSize: 15 }}>
            <strong>Update available: v{status.update.version}</strong>
          </div>

          {status.update.body && (
            <div className="update-markdown">
              <ReactMarkdown
                remarkPlugins={[remarkGfm]}
                components={{
                  a: ({ href, children }) => (
                    <a
                      href={href}
                      onClick={(e) => {
                        e.preventDefault();
                        if (href) api.openExternalUrl(href).catch(() => {});
                      }}
                    >
                      {children}
                    </a>
                  ),
                }}
              >
                {status.update.body}
              </ReactMarkdown>
            </div>
          )}

          <button
            onClick={() => installUpdate(status.update)}
            style={{ marginTop: 12 }}
          >
            Download &amp; install
          </button>

          <style>{`
            .update-markdown {
              font-size: 13px;
              line-height: 1.6;
              color: var(--md-on-surface-variant);
              padding: 12px 14px;
              border-radius: 8px;
              background: var(--md-surface);
            }
            .update-markdown > :first-child { margin-top: 0; }
            .update-markdown > :last-child  { margin-bottom: 0; }
            .update-markdown h1,
            .update-markdown h2,
            .update-markdown h3,
            .update-markdown h4 {
              color: var(--md-on-surface);
              margin: 12px 0 6px 0;
              font-weight: 600;
              line-height: 1.3;
            }
            .update-markdown h1 { font-size: 16px; }
            .update-markdown h2 { font-size: 15px; }
            .update-markdown h3 { font-size: 14px; }
            .update-markdown h4 { font-size: 13px; }
            .update-markdown p { margin: 6px 0; }
            .update-markdown ul,
            .update-markdown ol {
              margin: 6px 0;
              padding-left: 20px;
            }
            .update-markdown li { margin: 2px 0; }
            .update-markdown li > p { margin: 2px 0; }
            .update-markdown code {
              background: var(--md-surface-variant);
              color: var(--md-on-surface);
              padding: 1px 5px;
              border-radius: 4px;
              font-family: var(--md-font-mono);
              font-size: 0.92em;
            }
            .update-markdown pre {
              background: var(--md-surface-variant);
              color: var(--md-on-surface);
              padding: 10px 12px;
              border-radius: 6px;
              overflow-x: auto;
              margin: 8px 0;
              font-size: 12px;
            }
            .update-markdown pre code {
              background: transparent;
              padding: 0;
              font-size: 1em;
            }
            .update-markdown a {
              color: var(--md-primary);
              text-decoration: underline;
              cursor: pointer;
            }
            .update-markdown a:hover {
              opacity: 0.85;
            }
            .update-markdown blockquote {
              border-left: 3px solid var(--md-primary);
              margin: 8px 0;
              padding: 2px 12px;
              color: var(--md-on-surface-variant);
              font-style: italic;
            }
            .update-markdown table {
              border-collapse: collapse;
              margin: 8px 0;
              font-size: 12px;
            }
            .update-markdown th,
            .update-markdown td {
              border: 1px solid var(--md-outline);
              padding: 4px 8px;
              text-align: left;
            }
            .update-markdown th {
              background: var(--md-surface-variant);
              font-weight: 600;
            }
            .update-markdown hr {
              border: none;
              border-top: 1px solid var(--md-surface-variant);
              margin: 12px 0;
            }
            .update-markdown img {
              max-width: 100%;
              border-radius: 6px;
            }
            .update-markdown input[type="checkbox"] {
              margin-right: 6px;
            }
          `}</style>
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
