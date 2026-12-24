import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../services/tauri";
import type { PlaylistRow } from "../types/audio";

export default function PlaylistsPage() {
  const [playlists, setPlaylists] = useState<PlaylistRow[]>([]);
  const [name, setName] = useState("");

  async function refresh() { setPlaylists(await api.listPlaylists()); }
  useEffect(() => { refresh(); }, []);

  async function create() {
    const n = name.trim();
    if (!n) return;
    await api.createPlaylist(n);
    setName("");
    await refresh();
  }

  async function remove(id: string, current: string) {
    if (!confirm(`Delete playlist "${current}"?`)) return;
    await api.deletePlaylist(id);
    await refresh();
  }

  return (
    <section>
      <h1>Playlists</h1>
      <div style={{ display: "flex", gap: 8, margin: "16px 0" }}>
        <input value={name} onChange={e => setName(e.target.value)}
               placeholder="New playlist name"
               style={{ padding: "6px 10px", borderRadius: 8,
                        border: "1px solid var(--md-outline)",
                        background: "transparent", color: "inherit" }} />
        <button onClick={create}>Create</button>
      </div>
      <ul style={{ listStyle: "none", padding: 0 }}>
        {playlists.map(p => (
          <li key={p.id} style={{ display: "flex", alignItems: "center", padding: "6px 0", gap: 8 }}>
            <Link to={`/playlists/${p.id}`} style={{ flex: 1, color: "inherit" }}>
              {p.name} · {p.track_count}
            </Link>
            <button onClick={() => remove(p.id, p.name)}>Delete</button>
          </li>
        ))}
      </ul>
    </section>
  );
}