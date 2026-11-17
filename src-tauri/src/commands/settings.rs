use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use serde::Serialize;
use tauri::State;

use crate::{
    launcher::manifest::{LauncherManifest, ManifestState},
    storage::{
        config::Config,
        instance::{Instance, migrate_legacy_game_dir},
        paths::AppPaths,
    },
};

#[derive(Serialize)]
pub struct LocalModInfo {
    name: String,
    size: u64,
    managed: bool,
}

#[derive(Serialize)]
pub struct SettingsData {
    installation_directory: String,
    local_mods: Vec<LocalModInfo>,
}

fn current_game_dir(
    paths: &AppPaths,
    config: &Mutex<Config>,
    manifest: Option<&LauncherManifest>,
) -> Result<PathBuf, String> {
    let (selected, configured_dir, selected_server) = {
        let config = config.lock().map_err(|error| error.to_string())?;
        (
            config.selected_instance.clone(),
            config.installation_dir.clone(),
            config.selected_server_id.clone(),
        )
    };
    let id = selected.ok_or("Aucune instance sélectionnée")?;
    let instance = Instance::load(&paths.profiles, &id)?;
    let installation_root = configured_dir
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from);
    if installation_root
        .as_ref()
        .is_some_and(|path| !path.is_absolute())
    {
        return Err("Le dossier d’installation doit être un chemin absolu.".into());
    }
    let pack = manifest.map(|manifest| &manifest.modpack);
    let server = pack.and_then(|pack| pack.find_server(selected_server.as_deref()));
    let server_id = server
        .map(|server| server.id.as_str())
        .filter(|server_id| !server_id.is_empty())
        .or(selected_server.as_deref())
        .unwrap_or(&id);
    let is_first_server = pack
        .and_then(|pack| pack.servers.first())
        .is_none_or(|first| first.id == server_id);
    let game_dir = paths.client_game_dir(&instance, server_id, installation_root.as_deref());
    paths.migrate_legacy_client_data(
        &instance,
        server_id,
        installation_root.as_deref(),
        &game_dir,
        is_first_server,
    )?;
    Ok(game_dir)
}

fn managed_mod_names(
    manifest: Option<LauncherManifest>,
    selected_server_id: Option<&str>,
    mods_dir: &Path,
) -> HashSet<String> {
    let from_manifest = manifest
        .as_ref()
        .map(|manifest| {
            let server = manifest.modpack.find_server(selected_server_id);
            manifest
                .modpack
                .mods_for(server)
                .iter()
                .map(|item| item.name.to_ascii_lowercase())
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default();
    if !from_manifest.is_empty() {
        return from_manifest;
    }
    fs::read(mods_dir.join(".heretic-managed-mods.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

fn scan_local_mods(
    directory: &Path,
    managed: &HashSet<String>,
) -> Result<Vec<LocalModInfo>, String> {
    let mods_dir = directory.join("mods");
    if !mods_dir.exists() {
        return Ok(Vec::new());
    }
    let mut mods = Vec::new();
    for entry in fs::read_dir(mods_dir).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            continue;
        }
        let metadata = entry.metadata().map_err(|error| error.to_string())?;
        mods.push(LocalModInfo {
            name: entry.file_name().to_string_lossy().into_owned(),
            size: metadata.len(),
            managed: managed.contains(&entry.file_name().to_string_lossy().to_ascii_lowercase()),
        });
    }
    mods.sort_by_key(|item| item.name.to_lowercase());
    Ok(mods)
}

#[tauri::command]
pub fn get_settings_data(
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    manifest: State<'_, ManifestState>,
) -> Result<SettingsData, String> {
    let manifest = manifest
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let game_dir = current_game_dir(&paths, &config, manifest.as_ref())?;
    let (selected_server_id, installation_root) = {
        let config = config.lock().map_err(|error| error.to_string())?;
        (
            config.selected_server_id.clone(),
            config.installation_dir.clone(),
        )
    };
    let mods_dir = game_dir.join("mods");
    let managed = managed_mod_names(manifest, selected_server_id.as_deref(), &mods_dir);
    Ok(SettingsData {
        installation_directory: installation_root
            .unwrap_or_else(|| paths.profiles.to_string_lossy().into_owned()),
        local_mods: scan_local_mods(&game_dir, &managed)?,
    })
}

#[tauri::command]
pub fn set_installation_directory(
    directory: Option<String>,
    config: State<'_, Mutex<Config>>,
    paths: State<'_, AppPaths>,
    manifest: State<'_, ManifestState>,
) -> Result<String, String> {
    let normalized = directory
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if let Some(path) = &normalized {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err("Le dossier d’installation doit être un chemin absolu.".into());
        }
        fs::create_dir_all(&path).map_err(|error| error.to_string())?;
    }

    let manifest = manifest
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let (instance_id, server_id) = {
        let config = config.lock().map_err(|error| error.to_string())?;
        (
            config
                .selected_instance
                .clone()
                .ok_or("Aucune instance sélectionnée")?,
            config.selected_server_id.clone(),
        )
    };
    let instance = Instance::load(&paths.profiles, &instance_id)?;
    let pack = manifest.as_ref().map(|manifest| &manifest.modpack);
    let server = pack.and_then(|pack| pack.find_server(server_id.as_deref()));
    let resolved_server_id = server
        .map(|server| server.id.as_str())
        .filter(|server_id| !server_id.is_empty())
        .or(server_id.as_deref())
        .unwrap_or(&instance_id);
    let installation_root = normalized.as_deref().map(Path::new);
    let destination = paths.client_game_dir(&instance, resolved_server_id, installation_root);
    let source = current_game_dir(&paths, &config, manifest.as_ref())?;
    migrate_legacy_game_dir(&source, &destination)?;

    let mut config_guard = config.lock().map_err(|error| error.to_string())?;
    config_guard.installation_dir = normalized;
    config_guard.save(&paths.config)?;
    Ok(destination.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn add_local_mods(
    source_paths: Vec<String>,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    manifest: State<'_, ManifestState>,
) -> Result<Vec<LocalModInfo>, String> {
    if source_paths.is_empty() {
        return Err("Aucun fichier sélectionné.".into());
    }
    let current_manifest = manifest
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let game_dir = current_game_dir(&paths, &config, current_manifest.as_ref())?;
    let selected_server_id = config
        .lock()
        .map_err(|error| error.to_string())?
        .selected_server_id
        .clone();
    let mods_dir = game_dir.join("mods");
    fs::create_dir_all(&mods_dir).map_err(|error| error.to_string())?;
    let managed = managed_mod_names(current_manifest, selected_server_id.as_deref(), &mods_dir);
    let mut added = HashSet::new();

    for source in source_paths {
        let source = PathBuf::from(source);
        let name = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("Nom de fichier invalide : {}", source.display()))?;
        if !source.is_file()
            || !source
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            return Err(format!("Sélectionne uniquement des fichiers .jar : {name}"));
        }
        if managed.contains(&name.to_ascii_lowercase()) {
            return Err(format!(
                "{name} est géré par le modpack et ne peut pas être remplacé."
            ));
        }
        if !added.insert(name.to_ascii_lowercase()) {
            return Err(format!(
                "Le fichier {name} a été sélectionné plusieurs fois."
            ));
        }
        let size = fs::metadata(&source)
            .map_err(|error| error.to_string())?
            .len();
        if size == 0 || size > 1_073_741_824 {
            return Err(format!("Taille invalide pour le mod {name}."));
        }
        let destination = mods_dir.join(name);
        if destination.exists() {
            return Err(format!("Un mod nommé {name} est déjà installé."));
        }
        let temporary = destination.with_extension("jar.part");
        fs::copy(&source, &temporary).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &destination).map_err(|error| error.to_string())?;
    }
    scan_local_mods(&game_dir, &managed)
}

#[tauri::command]
pub fn remove_local_mod(
    name: String,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    manifest: State<'_, ManifestState>,
) -> Result<Vec<LocalModInfo>, String> {
    let filename = Path::new(&name)
        .file_name()
        .and_then(|value| value.to_str());
    if filename != Some(name.as_str()) || !name.to_ascii_lowercase().ends_with(".jar") {
        return Err("Nom de mod invalide.".into());
    }
    let current_manifest = manifest
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone();
    let game_dir = current_game_dir(&paths, &config, current_manifest.as_ref())?;
    let selected_server_id = config
        .lock()
        .map_err(|error| error.to_string())?
        .selected_server_id
        .clone();
    let managed = managed_mod_names(
        current_manifest,
        selected_server_id.as_deref(),
        &game_dir.join("mods"),
    );
    if managed.contains(&name.to_ascii_lowercase()) {
        return Err("Ce mod est géré par le modpack et ne peut pas être supprimé ici.".into());
    }
    let mods_dir = game_dir.join("mods");
    let mod_path = mods_dir.join(&name);
    if !mod_path.is_file() {
        return Err("Ce mod local n’existe plus.".into());
    }
    fs::remove_file(mod_path).map_err(|error| error.to_string())?;
    scan_local_mods(&game_dir, &managed)
}
