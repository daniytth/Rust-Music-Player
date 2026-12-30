import { useEffect, useState } from "react";
import { MdDelete, MdRefresh, MdWarningAmber } from "react-icons/md";
import { api } from "../services/tauri";
import type { DuplicateGroup } from "../types/library";

interface Props {
  onChanged: () => void;
}

export default function DuplicatesView({ onChanged }: Props) {
  const [groups, setGroups] = useState<DuplicateGroup[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);

  async function load() {
    setLoading(true);
    setError(null);
    try {
      setGroups(await api.findDuplicates());
    } catch (e) {
      setError(String(e));
      setGroups([]);
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
  }, []);

  async function removeDuplicate(trackId: string, deleteFile: boolean) {
    try {
      await api.deleteDuplicate(trackId, deleteFile);
      setConfirmDelete(null);
      await load();
      onChanged();
    } catch (e) {
      setError(String(e));
    }
  }

  if (loading) {
    return (
      <p style={{ color: "var(--md-on-surface-variant)" }}>
        Scanning for duplicates…
      </p>
    );
  }

  if (error) {
    return (
      <div
        style={{
          padding: "8px 12px",
          borderRadius: 8,
          background: "color-mix(in srgb, var(--md-error) 12%, transparent)",
          color: "var(--md-error)",
          fontSize: 13,
        }}
      >
        {error}
      </div>
    );
  }

  if (groups.length === 0) {
    return (
      <div
        style={{
          textAlign: "center",
          padding: "48px 0",
          color: "var(--md-on-surface-variant)",
        }}
      >
        <MdWarningAmber size={48} style={{ opacity: 0.4, marginBottom: 8 }} />
        <div>No duplicates found</div>
        <div style={{ fontSize: 13, marginTop: 4 }}>
          Duplicates are grouped by title + artist + album + duration.
        </div>
        <button onClick={load} style={{ marginTop: 16 }}>
          <MdRefresh
            size={16}
            style={{ marginRight: 4, verticalAlign: "middle" }}
          />
          Re-scan
        </button>
      </div>
    );
  }

  return (
    <div>
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "center",
          marginBottom: 12,
        }}
      >
        <div style={{ color: "var(--md-on-surface-variant)", fontSize: 13 }}>
          {groups.length} duplicate group{groups.length === 1 ? "" : "s"} found
        </div>
        <button onClick={load}>
          <MdRefresh
            size={16}
            style={{ marginRight: 4, verticalAlign: "middle" }}
          />
          Re-scan
        </button>
      </div>

      {groups.map((group, gi) => (
        <div
          key={gi}
          style={{
            marginBottom: 16,
            padding: 12,
            borderRadius: 8,
            background: "var(--md-surface-variant)",
          }}
        >
          <div
            style={{
              fontSize: 12,
              color: "var(--md-on-surface-variant)",
              marginBottom: 8,
            }}
          >
            Grouped by: {group.reason}
          </div>

          {group.tracks.map((t) => (
            <div
              key={t.id}
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                padding: "6px 0",
                borderBottom:
                  "1px solid color-mix(in srgb, currentColor 15%, transparent)",
              }}
            >
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ fontWeight: 500 }}>
                  {t.title ?? "(no title)"} — {t.artist ?? "Unknown"}
                </div>
                <div
                  style={{
                    fontSize: 12,
                    color: "var(--md-on-surface-variant)",
                    overflow: "hidden",
                    textOverflow: "ellipsis",
                    whiteSpace: "nowrap",
                  }}
                >
                  {t.path}
                </div>
              </div>
              {t.suggestedKeep && (
                <span
                  style={{
                    padding: "2px 8px",
                    borderRadius: 999,
                    background: "var(--md-primary-container)",
                    color: "var(--md-on-primary-container)",
                    fontSize: 11,
                    fontWeight: 500,
                  }}
                >
                  Suggested keep
                </span>
              )}
              <button
                onClick={() => setConfirmDelete(t.id)}
                style={{ color: "var(--md-error)" }}
                title="Remove from library"
              >
                <MdDelete size={18} />
              </button>
            </div>
          ))}
        </div>
      ))}

      {confirmDelete && (
        <div
          onClick={(e) => {
            if (e.target === e.currentTarget) setConfirmDelete(null);
          }}
          style={{
            position: "fixed",
            inset: 0,
            background: "rgba(0,0,0,0.5)",
            zIndex: 200,
            display: "flex",
            alignItems: "center",
            justifyContent: "center",
          }}
        >
          <div
            style={{
              background: "var(--md-surface)",
              borderRadius: 12,
              padding: 20,
              maxWidth: 400,
              boxShadow: "var(--md-elev-3)",
            }}
          >
            <h3 style={{ marginTop: 0 }}>Remove duplicate?</h3>
            <p style={{ color: "var(--md-on-surface-variant)", fontSize: 13 }}>
              Choose whether to remove just the library entry or also delete the
              file from disk.
            </p>
            <div
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 8,
                marginTop: 16,
              }}
            >
              <button
                onClick={() => removeDuplicate(confirmDelete, false)}
                style={{ background: "var(--md-surface-variant)" }}
              >
                Remove from library only
              </button>
              <button
                onClick={() => removeDuplicate(confirmDelete, true)}
                style={{
                  background: "var(--md-error)",
                  color: "var(--md-on-error)",
                  fontWeight: 500,
                }}
              >
                Delete file from disk too
              </button>
              <button onClick={() => setConfirmDelete(null)}>Cancel</button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
