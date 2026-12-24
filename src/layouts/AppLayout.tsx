import { NavLink, Route, Routes } from "react-router-dom";
import PlaybackBar from "../components/PlaybackBar";
import HomePage from "../pages/HomePage";
import LibraryPage from "../pages/LibraryPage";
import PlaylistsPage from "../pages/PlaylistsPage";
import PlaylistDetailPage from "../pages/PlaylistDetailPage";
import SearchPage from "../pages/SearchPage";
import LyricsPage from "../pages/LyricsPage";
import DownloadsPage from "../pages/DownloadsPage";
import SettingsPage from "../pages/SettingsPage";

const NAV = [
  { to: "/",          label: "Home" },
  { to: "/library",   label: "Library" },
  { to: "/playlists", label: "Playlists" },
  { to: "/search",    label: "Search" },
  { to: "/lyrics",    label: "Lyrics" },
  { to: "/downloads", label: "Downloads" },
  { to: "/settings",  label: "Settings" },
];

export default function AppLayout() {
  return (
    <div className="app-layout">
      <nav className="nav-rail" aria-label="Primary">
        {NAV.map(n => (
          <NavLink key={n.to} to={n.to} end={n.to === "/"}>{n.label}</NavLink>
        ))}
      </nav>
      <main className="app-main">
        <Routes>
          <Route path="/"          element={<HomePage />} />
          <Route path="/library"   element={<LibraryPage />} />
          <Route path="/playlists" element={<PlaylistsPage />} />
          <Route path="/playlists/:id" element={<PlaylistDetailPage />} />
          <Route path="/search"    element={<SearchPage />} />
          <Route path="/lyrics"    element={<LyricsPage />} />
          <Route path="/downloads" element={<DownloadsPage />} />
          <Route path="/settings"  element={<SettingsPage />} />
        </Routes>
      </main>
      <PlaybackBar />
      <style>{`
        .app-layout {
          display: grid;
          grid-template-columns: 200px 1fr;
          grid-template-rows: 1fr 84px;
          grid-template-areas: "nav main" "bar bar";
          height: 100vh;
        }
        .nav-rail {
          grid-area: nav;
          padding: var(--md-space-4);
          border-right: 1px solid var(--md-surface-variant);
          display: flex; flex-direction: column; gap: var(--md-space-1);
        }
        .nav-rail a {
          text-decoration: none; color: var(--md-on-surface-variant);
          padding: var(--md-space-2) var(--md-space-3);
          border-radius: var(--md-radius-full);
          transition: background var(--md-dur-short) var(--md-ease-standard);
        }
        .nav-rail a:hover { background: var(--md-surface-variant); }
        .nav-rail a.active {
          background: var(--md-primary-container);
          color: var(--md-on-primary-container);
        }
        .app-main { grid-area: main; overflow: auto; padding: var(--md-space-5); }
      `}</style>
    </div>
  );
}