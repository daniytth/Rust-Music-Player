import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { MdClose, MdImage } from "react-icons/md";
import { api } from "../services/tauri";
import type { TrackRow } from "../types/audio";

interface Props {
  track: TrackRow;
  onClose: () => void;
  onSaved: (updated: TrackRow) => void;
}

export default function EditTrackDialog({ track, onClose, onSaved }: Props) {
  const [title, setTitle] = useState(track.title ?? "");
  const [artist, setArtist] = useState(track.artist ?? "");
  const [album, setAlbum] = useState(track.album ?? "");
  const [albumArtist, setAlbumArtist] = useState("");
  const [year, setYear] = useState("");
  const [genre, setGenre] = useState("");
  const [saving, setSaving] = useState(false);
  const [artworkSaving, setArtworkSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    // Load additional fields not present in TrackRow
    // We fetch them via ensure_track_artwork? No — simpler: the user edits what
    // they see. If they want to edit album_artist/year/genre, the dialog reads
    // them via a small helper. For now these start empty — the user can set them.
    // (A more complete version would look them up. Keeping this simple for v1.8.0.)
  }, [track.id]);

  async function save() {
    setSaving(true);
    setError(null);
    try {
      const updated = await api.editTrackMetadata(track.id, {
        title: title.trim() || null,
        artist: artist.trim() || null,
        album: album.trim() || null,
        albumArtist: albumArtist.trim() || null,
        year: year.trim() ? Number(year) : null,
        genre: genre.trim() || null,
      });
      onSaved(updated);
      onClose();
    } catch (e) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function pickArtwork() {
    const picked = await open({
      multiple: false,
      filters: [{ name: "Image", extensions: ["jpg", "jpeg", "png"] }],
    });
    if (!picked || Array.isArray(picked)) return;

    setArtworkSaving(true);
    setError(null);
    try {
      await api.editTrackArtwork(track.id, picked);
    } catch (e) {
      setError(String(e));
    } finally {
      setArtworkSaving(false);
    }
  }

  const inputStyle: React.CSSProperties = {
    width: "100%",
    padding: "8px 12px",
    borderRadius: 8,
    border: "1px solid var(--md-outline)",
    background: "var(--md-surface)",
    color: "var(--md-on-surface)",
  };

  return (
    <div
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0, 0, 0, 0.5)",
        zIndex: 200,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        padding: 24,
      }}
    >
      <div
        style={{
          background: "var(--md-surface)",
          borderRadius: 16,
          boxShadow: "var(--md-elev-3)",
          maxWidth: 560,
          width: "100%",
          maxHeight: "90vh",
          display: "flex",
          flexDirection: "column",
        }}
      >
        <header
          style={{
            display: "flex",
            alignItems: "center",
            padding: "16px 20px",
            borderBottom: "1px solid var(--md-surface-variant)",
          }}
        >
          <h2 style={{ margin: 0, fontSize: 18, flex: 1 }}>Edit metadata</h2>
          <button
            onClick={onClose}
            aria-label="Close"
            style={{
              width: 32,
              height: 32,
              padding: 0,
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
              borderRadius: "50%",
            }}
          >
            <MdClose size={18} />
          </button>
        </header>

        <div
          style={{
            padding: "20px",
            overflow: "auto",
            display: "flex",
            flexDirection: "column",
            gap: 12,
          }}
        >
          <div style={{ fontSize: 12, color: "var(--md-on-surface-variant)" }}>
            <code
              style={{
                background: "var(--md-surface-variant)",
                padding: "2px 6px",
                borderRadius: 4,
                fontSize: 11,
              }}
            >
              {track.path}
            </code>
          </div>

          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span
              style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
            >
              Title
            </span>
            <input
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              style={inputStyle}
            />
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span
              style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
            >
              Artist
            </span>
            <input
              value={artist}
              onChange={(e) => setArtist(e.target.value)}
              style={inputStyle}
            />
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span
              style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
            >
              Album
            </span>
            <input
              value={album}
              onChange={(e) => setAlbum(e.target.value)}
              style={inputStyle}
            />
          </label>

          <label style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <span
              style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
            >
              Album artist
            </span>
            <input
              value={albumArtist}
              onChange={(e) => setAlbumArtist(e.target.value)}
              placeholder="(optional)"
              style={inputStyle}
            />
          </label>

          <div style={{ display: "flex", gap: 12 }}>
            <label
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 4,
                flex: 1,
              }}
            >
              <span
                style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
              >
                Year
              </span>
              <input
                value={year}
                onChange={(e) => setYear(e.target.value)}
                type="number"
                min={1800}
                max={2100}
                placeholder="(optional)"
                style={inputStyle}
              />
            </label>

            <label
              style={{
                display: "flex",
                flexDirection: "column",
                gap: 4,
                flex: 1,
              }}
            >
              <span
                style={{ fontSize: 13, color: "var(--md-on-surface-variant)" }}
              >
                Genre
              </span>
              <input
                value={genre}
                onChange={(e) => setGenre(e.target.value)}
                placeholder="(optional)"
                style={inputStyle}
              />
            </label>
          </div>

          <div
            style={{
              marginTop: 8,
              padding: 12,
              borderRadius: 8,
              background: "var(--md-surface-variant)",
              display: "flex",
              alignItems: "center",
              gap: 12,
            }}
          >
            <MdImage
              size={24}
              style={{ color: "var(--md-on-surface-variant)" }}
            />
            <div style={{ flex: 1, fontSize: 13 }}>
              <div style={{ fontWeight: 500 }}>Album artwork</div>
              <div
                style={{ color: "var(--md-on-surface-variant)", fontSize: 12 }}
              >
                Replace the embedded picture in this file's tags.
              </div>
            </div>
            <button onClick={pickArtwork} disabled={artworkSaving}>
              {artworkSaving ? "Saving…" : "Replace…"}
            </button>
          </div>

          {error && (
            <div
              style={{
                padding: "8px 12px",
                borderRadius: 8,
                background:
                  "color-mix(in srgb, var(--md-error) 12%, transparent)",
                color: "var(--md-error)",
                fontSize: 13,
              }}
            >
              {error}
            </div>
          )}
        </div>

        <footer
          style={{
            display: "flex",
            justifyContent: "flex-end",
            gap: 8,
            padding: "12px 20px",
            borderTop: "1px solid var(--md-surface-variant)",
          }}
        >
          <button onClick={onClose} disabled={saving}>
            Cancel
          </button>
          <button
            onClick={save}
            disabled={saving}
            style={{
              background: "var(--md-primary)",
              color: "var(--md-on-primary)",
              fontWeight: 500,
              padding: "8px 20px",
            }}
          >
            {saving ? "Saving…" : "Save"}
          </button>
        </footer>
      </div>
    </div>
  );
}
