# Desktop Music Player

A cross-platform desktop music player built with Tauri 2, Rust, React, and TypeScript.

Local playback, synchronized lyrics, YouTube search, a download manager supporting direct HTTP/HTTPS links and yt-dlp, and Discord Rich Presence.

For this needs to be yarn installed to work, or just change the src-tauri/tauri.conf.json want to be used.

Can Be Used: pnpm and npm

## Features

- **Local library** — recursive folder scanning, automatic metadata extraction, albums, artists, favorites, playback history
- **Playlists** — create, rename, delete, add/remove tracks
- **Queue management** — next, previous, shuffle, repeat (off / all / one), reorder
- **Lyrics** — synchronized (line / word) and plain, via LRCLib, cached locally
- **Search** — YouTube via Data API v3 (optional API key) or HTML fallback
- **Downloads** — direct HTTP/HTTPS URLs, or YouTube / YouTube Music via yt-dlp
- **Discord Rich Presence** — now playing status, with hide-when-paused
- **Themes** — light / dark / system, Material 3 design tokens

## Prerequisites

Optional but recommended:

| Tool                        | Why                                                                                           | Install (Windows)                                                         |
| --------------------------- | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| **yt-dlp**                  | Required for YouTube / YouTube Music downloads                                                | `winget install yt-dlp`                                                   |
| **ffmpeg**                  | Required for format conversion and metadata embedding; also enables the audio decode fallback | `winget install ffmpeg`                                                   |
| **YouTube Data API v3 key** | Reliable YouTube search                                                                       | [Google Cloud Console](https://console.cloud.google.com/apis/credentials) |

Everything else works offline with no external dependencies. Local playback, lyrics, and direct HTTP/HTTPS downloads do not require any of the above.

## Building from source

Requires Rust (stable), Node.js 20+, and pnpm 9+.

```bash
yarn install
yan tauri dev
```
