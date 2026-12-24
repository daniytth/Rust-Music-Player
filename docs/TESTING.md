# Cross-platform testing checklist

Before tagging `v1.0.0`, run through this checklist on **Windows 10/11**, **macOS 12+**, and **Ubuntu 22.04+**.

## Prerequisites

- [ ] `.deb` / `.exe` / `.dmg` installer built successfully (`pnpm tauri build`)
- [ ] Clean install on a fresh user account (or virtual machine) — no leftovers from previous dev builds

## Application startup

- [ ] App opens with no crash on first launch
- [ ] App opens with no crash after previous close
- [ ] App closes cleanly (no zombie process, no stuck audio device on Windows)
- [ ] Window resizes without artifacts below 900×600

## Local playback

- [ ] Add a folder containing MP3, M4A, FLAC, WAV files
- [ ] Scan completes and tracks appear in Library → Songs
- [ ] Play a track — audio is audible, playback bar updates
- [ ] Pause, resume, stop — each works
- [ ] Seek by dragging the progress bar
- [ ] Next / Previous / Shuffle / Repeat (all three modes) work
- [ ] Volume slider affects output
- [ ] Album artwork appears (extracted from tags)
- [ ] Opus file (Stacher6 or yt-dlp output) plays via ffmpeg fallback (install ffmpeg first)
- [ ] Transcode fallback shows one-time delay, subsequent plays are instant

## Library management

- [ ] Albums tab groups tracks correctly
- [ ] Artists tab groups tracks correctly
- [ ] Favorites toggle persists across restarts
- [ ] Recent tab shows playback history
- [ ] Search field filters songs by title, artist, album
- [ ] Create, rename, delete a playlist
- [ ] Add / remove a track from a playlist
- [ ] Reorder tracks in the queue drawer (↑/↓) — order persists across next/previous

## Lyrics

- [ ] Playing a track triggers LRCLib fetch
- [ ] Synced lyrics highlight the current line
- [ ] Lyrics drawer toggle (🎤 button) opens compact panel
- [ ] Lyrics page shows full-view lyrics
- [ ] Cache: reopen the same track → lyrics appear instantly (no network)
- [ ] Manual search: type wrong title → click "Search manually" → enter correct title → correct lyrics appear

## Search

- [ ] YouTube search returns results (no API key — HTML scraping fallback)
- [ ] YouTube search returns results (with API key — Data API v3)
- [ ] Video / Channel / Playlist kind switches all return results
- [ ] "Open" button launches the system browser to the correct URL

## Downloads — direct HTTP/HTTPS

- [ ] Download a direct HTTP URL (e.g. an MP3 from archive.org) — completes, file is playable
- [ ] Pause mid-download — status updates
- [ ] Resume — continues from where it left off (Range request)
- [ ] Cancel — partial file is deleted
- [ ] Remove from list — entry disappears

## Downloads — YouTube via yt-dlp

- [ ] Paste a YouTube Music URL — download starts
- [ ] Progress updates live
- [ ] File downloads to the configured destination folder
- [ ] Downloaded file plays in the app
- [ ] Settings → "Extra yt-dlp arguments": set `--audio-format mp3` → download another video → produces `.mp3`
- [ ] `yt-dlp not found` error when binary missing shows a clear message

## Discord Rich Presence

- [ ] Enable in Settings → status shows "● Connected as <username>"
- [ ] Play a track — Discord profile shows "Listening to <title>"
- [ ] Pause — status shows "Paused" (or disappears if hide-when-paused is enabled)
- [ ] Close Discord → app shows "Not connected" without crashing
- [ ] Reopen Discord → auto-reconnects within a few seconds

## Crash recovery

- [ ] Force-kill app while audio is playing — reopen, app works fine
- [ ] Force-kill app while download is in progress — reopen, download list shows interrupted entry; the downloaded file is left on disk (note: pause/resume from scratch, not from the partial file — known limitation, acceptable)

## Settings persistence

- [ ] Change theme, accent color, download dir — close and reopen → settings preserved
- [ ] Add a YouTube API key — reopen → key preserved
- [ ] Add yt-dlp path — reopen → path preserved
- [ ] Reorder lyrics providers — reopen → order preserved

## Platform-specific

### Windows

- [ ] Installer runs from a non-admin user account without UAC prompt
- [ ] Installer adds app to Start Menu → Programs
- [ ] App runs from a path containing spaces and non-ASCII characters
- [ ] No console window flashes when ffmpeg or yt-dlp is spawned (CREATE_NO_WINDOW flag works)

### macOS

- [ ] App opens on first launch (right-click → Open if unsigned)
- [ ] Audio output device switching works (system default device changes are picked up)
- [ ] No crashes when switching audio devices mid-playback

### Linux

- [ ] `.deb` installs and launches via app menu
- [ ] `.AppImage` runs without installation
- [ ] Audio output works via PulseAudio / PipeWire

## Performance smoke tests

- [ ] Scan a folder with 1000+ files — completes in reasonable time, UI stays responsive
- [ ] Search a 1000-track library — results appear within 1s
- [ ] Play music for 30 minutes — no memory growth beyond ~5% (check Activity Monitor / Task Manager)

## Sign-off

- [ ] All items above pass on **Windows**
- [ ] All items above pass on **macOS**
- [ ] All items above pass on **Linux**
- [ ] `git tag v1.0.0` pushed → GitHub Actions produces a draft release → downloaded installers tested once more from that release
