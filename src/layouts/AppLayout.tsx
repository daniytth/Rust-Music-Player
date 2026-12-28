import { NavLink, Route, Routes } from "react-router-dom";
import type { IconType } from "react-icons";
import {
  MdHome,
  MdLibraryMusic,
  MdQueueMusic,
  MdSearch,
  MdMic,
  MdGraphicEq,
  MdDownload,
  MdSettings,
} from "react-icons/md";
import TitleBar from "../components/TitleBar";
import PlaybackBar from "../components/PlaybackBar";
import HomePage from "../pages/HomePage";
import LibraryPage from "../pages/LibraryPage";
import PlaylistsPage from "../pages/PlaylistsPage";
import PlaylistDetailPage from "../pages/PlaylistDetailPage";
import SearchPage from "../pages/SearchPage";
import LyricsPage from "../pages/LyricsPage";
import VisualizerPage from "../pages/VisualizerPage";
import DownloadsPage from "../pages/DownloadsPage";
import SettingsPage from "../pages/SettingsPage";

const NAV: { to: string; label: string; Icon: IconType }[] = [
  { to: "/", label: "Home", Icon: MdHome },
  { to: "/library", label: "Library", Icon: MdLibraryMusic },
  { to: "/playlists", label: "Playlists", Icon: MdQueueMusic },
  { to: "/search", label: "Search", Icon: MdSearch },
  { to: "/lyrics", label: "Lyrics", Icon: MdMic },
  { to: "/visualizer", label: "Visualizer", Icon: MdGraphicEq },
  { to: "/downloads", label: "Downloads", Icon: MdDownload },
  { to: "/settings", label: "Settings", Icon: MdSettings },
];

export default function AppLayout() {
  return (
    <div className="app-layout">
      <TitleBar />

      <nav className="nav-rail" aria-label="Primary">
        {NAV.map(({ to, label, Icon }) => (
          <NavLink key={to} to={to} end={to === "/"}>
            <Icon className="nav-icon" size={20} aria-hidden />
            <span className="nav-label">{label}</span>
          </NavLink>
        ))}
      </nav>

      <main className="app-main">
        <Routes>
          <Route path="/" element={<HomePage />} />
          <Route path="/library" element={<LibraryPage />} />
          <Route path="/playlists" element={<PlaylistsPage />} />
          <Route path="/playlists/:id" element={<PlaylistDetailPage />} />
          <Route path="/search" element={<SearchPage />} />
          <Route path="/lyrics" element={<LyricsPage />} />
          <Route path="/visualizer" element={<VisualizerPage />} />
          <Route path="/downloads" element={<DownloadsPage />} />
          <Route path="/settings" element={<SettingsPage />} />
        </Routes>
      </main>

      <PlaybackBar />

      <style>{`
        .app-layout {
          display: grid;
          grid-template-columns: 220px 1fr;
          grid-template-rows: var(--md-titlebar-height) 1fr 84px;
          grid-template-areas:
            "titlebar titlebar"
            "nav      main"
            "bar      bar";
          height: 100vh;
          overflow: hidden;
        }
        .nav-rail {
          grid-area: nav;
          padding: var(--md-space-3) var(--md-space-2);
          border-right: 1px solid var(--md-surface-variant);
          display: flex;
          flex-direction: column;
          gap: 2px;
          overflow-y: auto;
        }
        .nav-rail a {
          display: flex;
          align-items: center;
          gap: 12px;
          text-decoration: none;
          color: var(--md-on-surface-variant);
          padding: 10px 14px;
          border-radius: var(--md-radius-sm);
          font-size: 14px;
          font-weight: 500;
          transition: background var(--md-dur-short) var(--md-ease-standard),
                      color var(--md-dur-short) var(--md-ease-standard);
        }
        .nav-rail a:hover {
          background: color-mix(in srgb, currentColor 8%, transparent);
        }
        .nav-rail a.active {
          background: var(--md-primary-container);
          color: var(--md-on-primary-container);
        }
        .nav-icon {
          flex-shrink: 0;
        }
        .nav-label {
          overflow: hidden;
          text-overflow: ellipsis;
          white-space: nowrap;
        }
        .app-main {
          grid-area: main;
          overflow: auto;
          padding: var(--md-space-5);
        }
      `}</style>
    </div>
  );
}
