mod audio;
mod commands;
mod database;
mod discord;
mod downloads;
mod library;
mod lyrics;
mod metadata;
mod online;
mod settings;

use parking_lot::Mutex;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::audio::sleep_timer::{SleepTimerKind, SleepTimerState};
use crate::audio::RgMode;
use crate::audio::VisualizerTap;

pub struct AppState {
    pub audio: Arc<Mutex<audio::AudioEngine>>,
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub downloads: Arc<downloads::DownloadManager>,
    pub discord: Arc<discord::DiscordManager>,
    pub sleep_timer: Arc<Mutex<Option<SleepTimerState>>>,
}

#[derive(Clone, Serialize)]
struct TrackChanged {
    path: String,
    index: usize,
    track_id: Option<String>,
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let db = database::open_or_init(app.handle())?;

            if let Ok(ua) = db.query_row(
                "SELECT value FROM settings WHERE key = 'lrcred_user_agent'",
                [],
                |r| r.get::<_, String>(0),
            ) {
                if !ua.trim().is_empty() {
                    lyrics::providers::lrcred::set_user_agent(ua);
                }
            }

            let saved_device: Option<String> = db
                .query_row(
                    "SELECT value FROM settings WHERE key = 'audio_device'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .ok()
                .filter(|s| !s.is_empty());

            let mut audio = audio::AudioEngine::with_device(saved_device.as_deref())?;

            if let Ok(speed_str) = db.query_row(
                "SELECT value FROM settings WHERE key = 'playback_speed'",
                [],
                |r| r.get::<_, String>(0),
            ) {
                if let Ok(speed) = speed_str.parse::<f32>() {
                    let _ = audio.set_speed(speed);
                }
            }
            if let Ok(mode_str) = db.query_row(
                "SELECT value FROM settings WHERE key = 'replaygain_mode'",
                [],
                |r| r.get::<_, String>(0),
            ) {
                let _ = audio.set_replaygain_mode(RgMode::from_str(&mode_str));
            }

            // v1.6.0: restore EQ state on startup
            {
                let enabled = db
                    .query_row(
                        "SELECT value FROM settings WHERE key = 'eq_enabled'",
                        [],
                        |r| r.get::<_, String>(0),
                    )
                    .map(|v| v == "true")
                    .unwrap_or(false);
                if enabled {
                    let preset = db
                        .query_row(
                            "SELECT value FROM settings WHERE key = 'eq_preset'",
                            [],
                            |r| r.get::<_, String>(0),
                        )
                        .unwrap_or_else(|_| "flat".to_string());
                    let gains: [f32; audio::eq_num_bands()] = if preset == "custom" {
                        db.query_row(
                            "SELECT value FROM settings WHERE key = 'eq_custom_gains'",
                            [],
                            |r| r.get::<_, String>(0),
                        )
                        .ok()
                        .and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or([0.0; audio::eq_num_bands()])
                    } else {
                        audio::eq_preset_gains(&preset).unwrap_or([0.0; audio::eq_num_bands()])
                    };
                    let _ = audio.set_eq(Some(gains));
                }
            }

            // Shared visualizer tap — the AudioEngine holds a clone, and
            // Tauri's state store gets another clone so commands can read
            // from it without acquiring the audio mutex.
            let visualizer_tap: VisualizerTap = audio.visualizer();

            let audio_arc = Arc::new(Mutex::new(audio));
            let db_arc = Arc::new(Mutex::new(db));
            let downloads = Arc::new(downloads::DownloadManager::new(
                db_arc.clone(),
                app.handle().clone(),
            ));
            let discord = Arc::new(discord::DiscordManager::new());
            let sleep_timer: Arc<Mutex<Option<SleepTimerState>>> = Arc::new(Mutex::new(None));

            app.manage(AppState {
                audio: audio_arc.clone(),
                db: db_arc.clone(),
                downloads,
                discord: discord.clone(),
                sleep_timer: sleep_timer.clone(),
            });
            app.manage(visualizer_tap);

            discord.spawn(app.handle().clone(), audio_arc.clone(), db_arc.clone());
            spawn_advance_thread(app.handle().clone(), audio_arc.clone(), db_arc, sleep_timer.clone());
            spawn_sleep_timer_ticker(app.handle().clone(), audio_arc, sleep_timer);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::import_files,
            commands::scan_folder,
            commands::get_music_folder,
            commands::list_tracks,
            commands::search_tracks,
            commands::list_albums,
            commands::list_album_tracks,
            commands::list_artists,
            commands::list_artist_tracks,
            commands::list_playlists,
            commands::create_playlist,
            commands::rename_playlist,
            commands::delete_playlist,
            commands::add_to_playlist,
            commands::remove_from_playlist,
            commands::list_playlist_tracks,
            commands::toggle_favorite,
            commands::list_favorites,
            commands::list_favorite_ids,
            commands::list_history,
            commands::clear_history,
            commands::ensure_track_artwork,
            commands::play_track,
            commands::play_next,
            commands::play_previous,
            commands::toggle_pause,
            commands::stop,
            commands::seek,
            commands::set_volume,
            commands::set_shuffle,
            commands::set_repeat,
            commands::get_position,
            commands::clear_queue,
            commands::set_queue_only,
            commands::audio_cache_clear,
            commands::list_audio_devices,
            commands::get_audio_device,
            commands::set_audio_device,
            commands::get_playback_options,
            commands::set_playback_speed,
            commands::set_replaygain_mode,
            commands::sleep_timer_get,
            commands::sleep_timer_set,
            commands::sleep_timer_cancel,
            commands::eq_presets,
            commands::get_eq,
            commands::set_eq,
            commands::visualizer_spectrum,
            commands::visualizer_waveform,
            commands::visualizer_set_enabled,
            commands::visualizer_get_style,
            commands::visualizer_set_style,
            commands::lyrics::lyrics_fetch,
            commands::lyrics::lyrics_cache_clear,
            commands::lyrics::lyrics_providers_list,
            commands::lyrics::lyrics_providers_set_enabled,
            commands::lyrics::lyrics_providers_reorder,
            commands::lyrics::lyrics_providers_reset,
            commands::lyrics::lrcred_get_user_agent,
            commands::lyrics::lrcred_set_user_agent,
            commands::online::youtube_search,
            commands::online::youtube_set_api_key,
            commands::online::youtube_get_api_key,
            commands::online::open_external_url,
            commands::downloads::download_start,
            commands::downloads::download_pause,
            commands::downloads::download_resume,
            commands::downloads::download_cancel,
            commands::downloads::download_remove,
            commands::downloads::download_list,
            commands::downloads::download_get,
            commands::downloads::download_open_folder,
            commands::downloads::download_get_dir,
            commands::downloads::download_set_dir,
            commands::downloads::ytdlp_get_path,
            commands::downloads::ytdlp_set_path,
            commands::downloads::ytdlp_get_cookies_from_browser,
            commands::downloads::ytdlp_set_cookies_from_browser,
            commands::downloads::ytdlp_get_extra_args,
            commands::downloads::ytdlp_set_extra_args,
            commands::downloads::ytdlp_available_browsers,
            commands::downloads::ytdlp_get_options,
            commands::downloads::ytdlp_set_options,
            commands::discord::discord_get_config,
            commands::discord::discord_set_config,
            commands::discord::discord_get_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn spawn_advance_thread(
    handle: AppHandle,
    audio: Arc<Mutex<audio::AudioEngine>>,
    db: Arc<Mutex<rusqlite::Connection>>,
    sleep_timer: Arc<Mutex<Option<SleepTimerState>>>,
) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));

        let finished = audio.lock().is_finished();
        if finished {
            let is_eot = {
                let st = sleep_timer.lock();
                matches!(st.as_ref().map(|s| &s.kind), Some(SleepTimerKind::EndOfTrack))
            };
            if is_eot {
                *sleep_timer.lock() = None;
                audio.lock().stop();
                let _ = handle.emit("sleep-timer:triggered", ());
                let _ = handle.emit("player:stopped", ());
                continue;
            }
        }

        let should_advance = {
            let engine = audio.lock();
            engine.is_finished() && !engine.queue().is_empty()
        };
        if !should_advance { continue; }

        let mut engine = audio.lock();
        let Some(path) = engine.play_next() else { continue };
        let index = engine.index();
        drop(engine);

        let conn = db.lock();
        library::record_play(&conn, &path);
        let track_id: Option<String> = conn
            .query_row(
                "SELECT id FROM tracks WHERE path = ?1",
                [&path.to_string_lossy().as_ref()],
                |r| r.get(0),
            )
            .ok();
        let _ = handle.emit(
            "player:track-changed",
            TrackChanged {
                path: path.to_string_lossy().into_owned(),
                index,
                track_id,
            },
        );
    });
}

fn spawn_sleep_timer_ticker(
    handle: AppHandle,
    audio: Arc<Mutex<audio::AudioEngine>>,
    sleep_timer: Arc<Mutex<Option<SleepTimerState>>>,
) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));

        let info = {
            let st = sleep_timer.lock();
            st.clone()
        };
        let Some(state) = info else { continue };

        if !matches!(state.kind, SleepTimerKind::Minutes(_)) {
            continue;
        }

        if state.is_expired() {
            audio.lock().pause();
            *sleep_timer.lock() = None;
            let _ = handle.emit("sleep-timer:triggered", ());
            let _ = handle.emit("player:stopped", ());
        } else if let Some(remaining) = state.remaining_secs() {
            let _ = handle.emit("sleep-timer:tick", remaining);
        }
    });
}