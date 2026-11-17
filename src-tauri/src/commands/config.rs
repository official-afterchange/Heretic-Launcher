use crate::storage::{config::Config, paths::AppPaths};
use std::sync::Mutex;
use tauri::State;

#[tauri::command]
pub fn get_config(config: State<'_, Mutex<Config>>) -> Config {
    config.lock().unwrap().clone()
}

#[tauri::command]
pub fn set_config(
    new_config: Config,
    config: State<'_, Mutex<Config>>,
    paths: State<'_, AppPaths>,
) -> Result<(), String> {
    let mut current = config.lock().map_err(|error| error.to_string())?;
    new_config.save(&paths.config)?;
    *current = new_config;
    Ok(())
}
