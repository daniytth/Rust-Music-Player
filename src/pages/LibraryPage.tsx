import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { listen } from "@tauri-apps/api/event";
import { MdEdit, MdFolder } from "react-icons/md";
import { api } from "../services/tauri";
import { usePlayer } from "../stores/player";
import type { AlbumRow, ArtistRow, HistoryRow, TrackRow } from "../types/audio";
import EditTrackDialog from "../components/EditTrackDialog";
import DuplicatesView from "../components/DuplicatesView";

type Tab =
  | "songs"
  | "albums"
  | "artists"
  | "favorites"
  | "recent"
  | "duplicates";

export default function LibraryPage() {
  const [tab, setTab] = useState<Tab>("songs");
  const [tracks, setTracks] = useState<TrackRow[]>([]);
  const [albums, setAlbums] = useState<AlbumRow[]>([]);
  const [artists, setArtists] = useState<ArtistRow[]>([]);
  const [favorites, setFavorites] = useState<TrackRow[]>([]);
  const [history, setHistory] = useState<HistoryRow[]>([]);
  const [favoriteIds, setFavoriteIds] = useState<Set<string>>(new Set());
  const [folder, setFolder] = useState<string | null>(null);
  const [scanInfo, setScanInfo] = useState<string>("");
  const [scanError, setScanError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [watchedFolder, setWatchedFolder] = useState<string | null>(null);
  const [editTrack, setEditTrack] = useState<TrackRow | null>(null);
  const [subview, setSubview] = useState<
    | { kind: "album"; album: AlbumRow }
    | { kind: "artist"; artist: string }
    | null
  >(null);
  const [subTracks, setSubTracks] = useState<TrackRow[]>([]);

  const loadQueue = usePlayer((s) => s.loadQueue);

  const refresh = useCallback(async () => {
    const [t, a, ar, f, ids, h, folder, watcher] = await Promise.all([
      api.listTracks(),
      api.listAlbums(),
      api.listArtists(),
      api.listFavorites(),
      api.listFavoriteIds(),
      api.listHistory(100),
      api.getMusicFolder(),
      api.watcherStatus(),
    ]);
    setTracks(t);
    setAlbums(a);
    setArtists(ar);
    setFavorites(f);
    setFavoriteIds(new Set(ids));
    setHistory(h);
    setFolder(folder);
    setWatchedFolder(watcher);
  }, []);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    const timer = setTimeout(() => {
      const q = searchQuery.trim();
      if (q === "") {
        api.listTracks().then(setTracks);
      } else {
        api.searchTracks(q).then(setTracks);
      }
    }, 150);
    return () => clearTimeout(timer);
  }, [searchQuery]);

  useEffect(() => {
    const unlisten = listen<{ scanned: number; added: number; total: number }>(
      "library:scan-progress",
      (e) => {
        const { scanned, added, total } = e.payload;
        setScanInfo(`Scanning ${scanned} / ${total} · added ${added}`);
      },
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  // v1.8.0: refresh when the watcher imports new files
  useEffect(() => {
    const unlisten = listen("library:auto-scan-done", () => {
      refresh();
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, [refresh]);

  async function onAddFolder() {
    setScanError(null);
    try {
      const picked = await open({ directory: true, multiple: false });
      if (!picked || Array.isArray(picked)) return;
      setScanInfo("Scanning…");
      const r = await api.scanFolder(picked);
      setScanInfo(
        `Scanned ${r.scanned} · added ${r.added} · skipped ${r.skipped_existing} · failed ${r.failed}`,
      );
      await refresh();
    } catch (e) {
      setScanInfo("");
      setScanError(`Folder scan failed: ${e}`);
    }
  }

  async function onImportFiles() {
    setScanError(null);
    try {
      const picked = await open({
        multiple: true,
        filters: [
          {
            name: "Audio",
            extensions: ["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus"],
          },
        ],
      });
      if (!picked) return;
      const paths = Array.isArray(picked) ? picked : [picked];
      if (paths.length === 0) return;
      const count = await api.importFiles(paths);
      setScanInfo(`Imported ${count} file${count === 1 ? "" : "s"}.`);
      await refresh();
    } catch (e) {
      setScanInfo("");
      setScanError(`Import failed: ${e}`);
    }
  }

  async function toggleWatcher() {
    try {
      if (watchedFolder) {
        await api.watcherStop();
      } else {
        const target = folder;
        if (!target) {
          setScanError("Scan a folder first before enabling the watcher.");
          return;
        }
        await api.watcherStart(target);
      }
      await refresh();
    } catch (e) {
      setScanError(`Watcher toggle failed: ${e}`);
    }
  }

  async function openAlbum(a: AlbumRow) {
    setSubview({ kind: "album", album: a });
    setSubTracks(await api.listAlbumTracks(a.album, a.album_artist));
  }

  async function openArtist(name: string) {
    setSubview({ kind: "artist", artist: name });
    setSubTracks(await api.listArtistTracks(name));
  }

  async function toggleFav(id: string) {
    const on = await api.toggleFavorite(id);
    setFavoriteIds((prev) => {
      const next = new Set(prev);
      on ? next.add(id) : next.delete(id);
      return next;
    });
    if (tab === "favorites") setFavorites(await api.listFavorites());
  }

  function onTrackEdited(updated: TrackRow) {
    setTracks((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
    if (subTracks.length > 0) {
      setSubTracks((prev) =>
        prev.map((t) => (t.id === updated.id ? updated : t)),
      );
    }
  }

  if (subview) {
    const heading =
      subview.kind === "album" ? subview.album.album : subview.artist;
    return (
      <section>
        <button
          onClick={() => {
            setSubview(null);
            setSubTracks([]);
          }}
        >
          ← Back
        </button>
        <h1>{heading}</h1>
        <TrackList
          tracks={subTracks}
          favorites={favoriteIds}
          onToggleFav={toggleFav}
          onPlay={(i) => loadQueue(subTracks, i)}
          onEdit={(t) => setEditTrack(t)}
        />
        {editTrack && (
          <EditTrackDialog
            track={editTrack}
            onClose={() => setEditTrack(null)}
            onSaved={onTrackEdited}
          />
        )}
      </section>
    );
  }

  return (
    <section>
      <header
        style={{
          display: "flex",
          gap: "var(--md-space-3)",
          alignItems: "center",
          flexWrap: "wrap",
        }}
      >
        <h1 style={{ flex: 1, margin: 0 }}>Library</h1>
        <button onClick={onAddFolder}>Add folder…</button>
        <button onClick={onImportFiles}>Import files…</button>
        <button onClick={refresh}>Refresh</button>
      </header>

      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          color: "var(--md-on-surface-variant)",
          margin: "var(--md-space-2) 0",
          flexWrap: "wrap",
        }}
      >
        {folder ? (
          <>
            Folder: <code>{folder}</code>
          </>
        ) : (
          "No library folder configured"
        )}
        {scanInfo && <> · {scanInfo}</>}
        {folder && (
          <>
            {" · "}
            <button
              onClick={toggleWatcher}
              title={watchedFolder ? "Watching for new files" : "Not watching"}
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 4,
                padding: "2px 8px",
                fontSize: 12,
                background: watchedFolder
                  ? "var(--md-primary-container)"
                  : "var(--md-surface-variant)",
                color: watchedFolder
                  ? "var(--md-on-primary-container)"
                  : "var(--md-on-surface-variant)",
                borderRadius: 999,
              }}
            >
              <MdFolder size={14} />
              {watchedFolder ? "Watching" : "Enable watcher"}
            </button>
          </>
        )}
      </div>

      {scanError && (
        <div
          style={{
            color: "var(--md-error)",
            background: "color-mix(in srgb, var(--md-error) 12%, transparent)",
            padding: "8px 12px",
            borderRadius: 8,
            margin: "8px 0",
            fontSize: 13,
          }}
        >
          {scanError}
        </div>
      )}

      <div style={{ margin: "12px 0" }}>
        <input
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          placeholder="Search title, artist, or album…"
          style={{
            width: "100%",
            maxWidth: 480,
            padding: "6px 10px",
            borderRadius: 8,
            border: "1px solid var(--md-outline)",
            background: "transparent",
            color: "inherit",
          }}
        />
      </div>

      <nav
        style={{
          display: "flex",
          gap: "var(--md-space-2)",
          margin: "var(--md-space-4) 0",
          flexWrap: "wrap",
        }}
      >
        {(
          [
            "songs",
            "albums",
            "artists",
            "favorites",
            "recent",
            "duplicates",
          ] as Tab[]
        ).map((t) => (
          <button
            key={t}
            onClick={() => setTab(t)}
            style={{
              background:
                tab === t ? "var(--md-primary-container)" : "transparent",
              color: tab === t ? "var(--md-on-primary-container)" : "inherit",
              padding: "6px 14px",
            }}
          >
            {t[0].toUpperCase() + t.slice(1)}
          </button>
        ))}
      </nav>

      {tab === "songs" && (
        <TrackList
          tracks={tracks}
          favorites={favoriteIds}
          onToggleFav={toggleFav}
          onPlay={(i) => loadQueue(tracks, i)}
          onEdit={(t) => setEditTrack(t)}
        />
      )}
      {tab === "albums" && (
        <ul style={{ listStyle: "none", padding: 0 }}>
          {albums.map((a) => (
            <li
              key={`${a.album}|${a.album_artist ?? ""}`}
              style={{ padding: "4px 0" }}
            >
              <button onClick={() => openAlbum(a)}>
                {a.album} {a.album_artist && <>— {a.album_artist}</>}
                {a.year && <> ({a.year})</>} · {a.track_count}
              </button>
            </li>
          ))}
        </ul>
      )}
      {tab === "artists" && (
        <ul style={{ listStyle: "none", padding: 0 }}>
          {artists.map((a) => (
            <li key={a.artist} style={{ padding: "4px 0" }}>
              <button onClick={() => openArtist(a.artist)}>
                {a.artist} · {a.track_count}
              </button>
            </li>
          ))}
        </ul>
      )}
      {tab === "favorites" && (
        <TrackList
          tracks={favorites}
          favorites={favoriteIds}
          onToggleFav={toggleFav}
          onPlay={(i) => loadQueue(favorites, i)}
          onEdit={(t) => setEditTrack(t)}
        />
      )}
      {tab === "recent" && (
        <ul style={{ listStyle: "none", padding: 0 }}>
          {history.map((h) => (
            <li key={h.id} style={{ padding: "4px 0" }}>
              {h.track.title ?? h.track.path.split("/").pop()} —{" "}
              {h.track.artist ?? "Unknown"}
              <span
                style={{ color: "var(--md-on-surface-variant)", marginLeft: 8 }}
              >
                {new Date(h.played_at * 1000).toLocaleString()}
              </span>
            </li>
          ))}
        </ul>
      )}
      {tab === "duplicates" && <DuplicatesView onChanged={refresh} />}

      {editTrack && (
        <EditTrackDialog
          track={editTrack}
          onClose={() => setEditTrack(null)}
          onSaved={onTrackEdited}
        />
      )}
    </section>
  );
}

function TrackList(props: {
  tracks: TrackRow[];
  favorites: Set<string>;
  onToggleFav: (id: string) => void;
  onPlay: (index: number) => void;
  onEdit: (track: TrackRow) => void;
}) {
  return (
    <ul style={{ listStyle: "none", padding: 0 }}>
      {props.tracks.map((t, i) => (
        <li
          key={t.id}
          style={{
            display: "flex",
            alignItems: "center",
            padding: "4px 0",
            gap: 8,
          }}
        >
          <button
            onClick={() => props.onPlay(i)}
            style={{ flex: 1, textAlign: "left" }}
          >
            {t.title ?? t.path.split("/").pop()} — {t.artist ?? "Unknown"}
          </button>
          <button
            onClick={() => props.onEdit(t)}
            aria-label="Edit metadata"
            title="Edit metadata"
            style={{
              width: 28,
              height: 28,
              padding: 0,
              display: "inline-flex",
              alignItems: "center",
              justifyContent: "center",
            }}
          >
            <MdEdit size={16} />
          </button>
          <button
            onClick={() => props.onToggleFav(t.id)}
            aria-label="Toggle favorite"
          >
            {props.favorites.has(t.id) ? "★" : "☆"}
          </button>
        </li>
      ))}
    </ul>
  );
}
