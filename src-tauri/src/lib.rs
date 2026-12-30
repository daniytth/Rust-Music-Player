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
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

use crate::audio::sleep_timer::{SleepTimerKind, SleepTimerState};
use crate::audio::{AdvanceResult, RgMode, VisualizerTap};
use crate::library::watcher::FolderWatcher;

pub struct AppState {
    pub audio: Arc<Mutex<audio::AudioEngine>>,
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub downloads: Arc<downloads::DownloadManager>,
    pub discord: Arc<discord::DiscordManager>,
    pub sleep_timer: Arc<Mutex<Option<SleepTimerState>>>,
    pub watcher: Arc<FolderWatcher>,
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

            // Restore EQ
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

            // Restore crossfade settings
            if let Ok(cf_str) = db.query_row(
                "SELECT value FROM settings WHERE key = 'crossfade_secs'",
                [],
                |r| r.get::<_, String>(0),
            ) {
                if let Ok(secs) = cf_str.parse::<f32>() {
                    audio.set_crossfade_secs(secs);
                }
            }
            if let Ok(skip_str) = db.query_row(
                "SELECT value FROM settings WHERE key = 'fade_skip_on_transcode'",
                [],
                |r| r.get::<_, String>(0),
            ) {
                audio.set_fade_skip_on_transcode(skip_str != "false");
            }

            let visualizer_tap: VisualizerTap = audio.visualizer();

            let audio_arc = Arc::new(Mutex::new(audio));
            let db_arc = Arc::new(Mutex::new(db));
            let downloads = Arc::new(downloads::DownloadManager::new(
                db_arc.clone(),
                app.handle().clone(),
            ));
            let discord = Arc::new(discord::DiscordManager::new());
            let sleep_timer: Arc<Mutex<Option<SleepTimerState>>> = Arc::new(Mutex::new(None));
            let watcher = Arc::new(FolderWatcher::new());

            // v1.8.0: auto-start watcher if previously enabled
            let watch_enabled = db_arc
                .lock()
                .query_row(
                    "SELECT value FROM settings WHERE key = 'watch_enabled'",
                    [],
                    |r| r.get::<_, String>(0),
                )
                .ok()
                .map(|v| v == "true")
                .unwrap_or(false);
            if watch_enabled {
                if let Ok(folder_str) = db_arc.lock().query_row(
                    "SELECT value FROM settings WHERE key = 'music_folder'",
                    [],
                    |r| r.get::<_, String>(0),
                ) {
                    let _ = watcher.start(
                        Path::new(&folder_str),
                        app.handle().clone(),
                        db_arc.clone(),
                    );
                }
            }

            app.manage(AppState {
                audio: audio_arc.clone(),
                db: db_arc.clone(),
                downloads,
                discord: discord.clone(),
                sleep_timer: sleep_timer.clone(),
                watcher,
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
            commands::set_crossfade_secs,
            commands::set_fade_skip_on_transcode,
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
            commands::library::find_duplicates,
            commands::library::delete_duplicate,
            commands::library::edit_track_metadata,
            commands::library::edit_track_artwork,
            commands::library::watcher_start,
            commands::library::watcher_stop,
            commands::library::watcher_status,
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

        // Sleep-timer EOT check runs BEFORE tick_advance
        let is_eot = {
            let st = sleep_timer.lock();
            matches!(st.as_ref().map(|s| &s.kind), Some(SleepTimerKind::EndOfTrack))
        };
        if is_eot {
            let finished = audio.lock().is_finished();
            if finished {
                *sleep_timer.lock() = None;
                audio.lock().stop();
                let _ = handle.emit("sleep-timer:triggered", ());
                let _ = handle.emit("player:stopped", ());
                continue;
            }
        }

        let result = audio.lock().tick_advance();

        match result {
            AdvanceResult::Continue | AdvanceResult::Preloading => {}
            AdvanceResult::TrackChanged => {
                let (path, index) = {
                    let engine = audio.lock();
                    (
                        engine.loaded_path().map(|p| p.to_path_buf()),
                        engine.index(),
                    )
                };
                if let Some(path) = path {
                    let (new_dur, next_dur, track_id): (Option<u64>, Option<u64>, Option<String>) = {
                        let conn = db.lock();
                        library::record_play(&conn, &path);

                        let new_dur: Option<u64> = conn
                            .query_row(
                                "SELECT duration_ms FROM tracks WHERE path = ?1",
                                [&path.to_string_lossy().as_ref()],
                                |r| r.get::<_, Option<i64>>(0),
                            )
                            .ok()
                            .flatten()
                            .and_then(|ms| if ms > 0 { Some(ms as u64) } else { None });

                        let next_path = audio.lock().peek_next_for_thread().map(|(_, p)| p);
                        let next_dur: Option<u64> = next_path
                            .as_ref()
                            .and_then(|np| {
                                conn.query_row(
                                    "SELECT duration_ms FROM tracks WHERE path = ?1",
                                    [&np.to_string_lossy().as_ref()],
                                    |r| r.get::<_, Option<i64>>(0),
                                )
                                .ok()
                                .flatten()
                            })
                            .and_then(|ms| if ms > 0 { Some(ms as u64) } else { None });

                        let track_id: Option<String> = conn
                            .query_row(
                                "SELECT id FROM tracks WHERE path = ?1",
                                [&path.to_string_lossy().as_ref()],
                                |r| r.get(0),
                            )
                            .ok();

                        (new_dur, next_dur, track_id)
                    };

                    {
                        let mut engine = audio.lock();
                        engine.set_current_duration_ms(new_dur);
                        engine.set_next_duration_ms(next_dur);
                    }

                    let _ = handle.emit(
                        "player:track-changed",
                        TrackChanged {
                            path: path.to_string_lossy().into_owned(),
                            index,
                            track_id,
                        },
                    );
                }
            }
        }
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