use crate::discord::{self, DiscordConfig, DiscordStatus};
use crate::AppState;
use tauri::State;

#[tauri::command]
pub fn discord_get_config(state: State<'_, AppState>) -> DiscordConfig {
    let conn = state.db.lock();
    discord::load_config(&conn)
}

#[tauri::command]
pub fn discord_set_config(
    cfg: DiscordConfig,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let conn = state.db.lock();
    discord::save_config(&conn, &cfg)
}

#[tauri::command]
pub fn discord_get_status(state: State<'_, AppState>) -> DiscordStatus {
    state.discord.get_status()
}