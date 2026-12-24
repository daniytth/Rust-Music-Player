import { useEffect, useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { api } from "../services/tauri";
import { usePlayer } from "../stores/player";
import type { TrackRow } from "../types/audio";

export default function PlaylistDetailPage() {
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const [tracks, setTracks] = useState<TrackRow[]>([]);
  const loadQueue = usePlayer(s => s.loadQueue);

  async function refresh() {
    if (!id) return;
    setTracks(await api.listPlaylistTracks(id));
  }
  useEffect(() => { refresh(); }, [id]);

  if (!id) return null;

  async function remove(trackId: string) {
    await api.removeFromPlaylist(id!, trackId);
    await refresh();
  }

  return (
    <section>
      <button onClick={() => nav("/playlists")}>← Back</button>
      <h1>Playlist</h1>
      <ul style={{ listStyle: "none", padding: 0 }}>
        {tracks.map((t, i) => (
          <li key={t.id} style={{ display: "flex", alignItems: "center", padding: "4px 0", gap: 8 }}>
            <button onClick={() => loadQueue(tracks, i)} style={{ flex: 1, textAlign: "left" }}>
              {t.title ?? t.path.split("/").pop()} — {t.artist ?? "Unknown"}
            </button>
            <button onClick={() => remove(t.id)}>Remove</button>
          </li>
        ))}
      </ul>
      {tracks.length === 0 && <p>Empty playlist.</p>}
    </section>
  );
}