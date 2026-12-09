// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Commandes Tauri de la page « Paramètres » :
// - afficher le dossier d'installation et la liste des mods du joueur ;
// - changer le dossier d'installation (avec copie des données existantes) ;
// - ajouter / supprimer des mods « locaux » (ajoutés à la main par le joueur).
//
// Distinction importante : un mod « géré » (managed) est installé par le modpack du
// manifest Heretic ; le joueur ne peut ni le supprimer ni le remplacer depuis le launcher.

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

/// Un fichier `.jar` présent dans le dossier `mods/`.
#[derive(Serialize)]
pub struct LocalModInfo {
    name: String,
    /// Taille en octets.
    size: u64,
    /// `true` si le mod appartient au modpack (non supprimable).
    managed: bool,
}

/// Données envoyées à la page Paramètres.
#[derive(Serialize)]
pub struct SettingsData {
    installation_directory: String,
    local_mods: Vec<LocalModInfo>,
}

/// Calcule le dossier de jeu actuel (instance sélectionnée + serveur sélectionné +
/// dossier d'installation éventuel) et y migre les anciennes données si nécessaire.
fn current_game_dir(
    paths: &AppPaths,
    config: &Mutex<Config>,
    manifest: Option<&LauncherManifest>,
) -> Result<PathBuf, String> {
    // Copie des valeurs utiles de la config dans un bloc, pour relâcher le verrou rapidement.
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
    // Dossier d'installation personnalisé ; une chaîne vide = pas de dossier personnalisé.
    let installation_root = configured_dir
        .as_deref()
        .filter(|path| !path.trim().is_empty())
        .map(PathBuf::from);
    // Un chemin relatif dépendrait du dossier courant : on l'interdit.
    if installation_root
        .as_ref()
        .is_some_and(|path| !path.is_absolute())
    {
        return Err("Le dossier d’installation doit être un chemin absolu.".into());
    }
    // Détermine l'identifiant du serveur, par ordre de préférence :
    // serveur trouvé dans le manifest → id mémorisé dans la config → id de l'instance.
    let pack = manifest.map(|manifest| &manifest.modpack);
    let server = pack.and_then(|pack| pack.find_server(selected_server.as_deref()));
    let server_id = server
        .map(|server| server.id.as_str())
        .filter(|server_id| !server_id.is_empty())
        .or(selected_server.as_deref())
        .unwrap_or(&id);
    // Est-ce le premier serveur du manifest ? (lui seul récupère les anciennes données)
    // `is_none_or` : vrai aussi s'il n'y a pas de manifest ou pas de serveur.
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

/// Renvoie les noms (en minuscules) des mods gérés par le modpack.
/// Source principale : le manifest. À défaut (hors ligne), on lit le fichier
/// `.heretic-managed-mods.json` écrit dans `mods/` lors de la dernière installation.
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
    // Plan B : liste sauvegardée localement (fichier absent ou invalide → ensemble vide).
    fs::read(mods_dir.join(".heretic-managed-mods.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

/// Liste les fichiers `.jar` du dossier `<directory>/mods`, triés par nom.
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
        // On ignore les dossiers et tout ce qui n'a pas l'extension .jar.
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

/// Données affichées à l'ouverture de la page Paramètres.
#[tauri::command]
pub fn get_settings_data(
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    manifest: State<'_, ManifestState>,
) -> Result<SettingsData, String> {
    // Copie du manifest en cache (peut être `None` s'il n'a pas encore été chargé).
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
        // Affiche le dossier personnalisé, ou le dossier `profiles/` par défaut.
        installation_directory: installation_root
            .unwrap_or_else(|| paths.profiles.to_string_lossy().into_owned()),
        local_mods: scan_local_mods(&game_dir, &managed)?,
    })
}

/// Change le dossier d'installation. `None` (ou vide) = revenir au dossier par défaut.
/// Les données du dossier actuel sont copiées vers le nouveau (sans écraser).
/// Renvoie le nouveau dossier de jeu.
#[tauri::command]
pub fn set_installation_directory(
    directory: Option<String>,
    config: State<'_, Mutex<Config>>,
    paths: State<'_, AppPaths>,
    manifest: State<'_, ManifestState>,
) -> Result<String, String> {
    // Nettoie la valeur reçue : espaces retirés, chaîne vide → None.
    let normalized = directory
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if let Some(path) = &normalized {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err("Le dossier d’installation doit être un chemin absolu.".into());
        }
        // Crée le dossier s'il n'existe pas (échoue si pas de droits d'écriture).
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
    // Même logique de choix du serveur que dans `current_game_dir`.
    let pack = manifest.as_ref().map(|manifest| &manifest.modpack);
    let server = pack.and_then(|pack| pack.find_server(server_id.as_deref()));
    let resolved_server_id = server
        .map(|server| server.id.as_str())
        .filter(|server_id| !server_id.is_empty())
        .or(server_id.as_deref())
        .unwrap_or(&instance_id);
    let installation_root = normalized.as_deref().map(Path::new);
    // Nouveau dossier de jeu (dans le nouveau dossier d'installation)…
    let destination = paths.client_game_dir(&instance, resolved_server_id, installation_root);
    // …ancien dossier de jeu (calculé avec la config actuelle, pas encore modifiée)…
    let source = current_game_dir(&paths, &config, manifest.as_ref())?;
    // …copie des mondes, options, mods, etc.
    migrate_legacy_game_dir(&source, &destination)?;

    // Enfin, on enregistre le nouveau dossier dans la config.
    let mut config_guard = config.lock().map_err(|error| error.to_string())?;
    config_guard.installation_dir = normalized;
    config_guard.save(&paths.config)?;
    Ok(destination.to_string_lossy().into_owned())
}

/// Copie des fichiers `.jar` choisis par le joueur dans le dossier `mods/`.
/// Renvoie la liste des mods mise à jour.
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
    // Noms déjà traités dans cet appel (pour détecter un même fichier sélectionné deux fois).
    let mut added = HashSet::new();

    for source in source_paths {
        let source = PathBuf::from(source);
        // Nom du fichier sans le chemin (ex. « sodium.jar »).
        let name = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("Nom de fichier invalide : {}", source.display()))?;
        // Doit être un vrai fichier .jar.
        if !source.is_file()
            || !source
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("jar"))
        {
            return Err(format!("Sélectionne uniquement des fichiers .jar : {name}"));
        }
        // Interdit de remplacer un mod du modpack.
        if managed.contains(&name.to_ascii_lowercase()) {
            return Err(format!(
                "{name} est géré par le modpack et ne peut pas être remplacé."
            ));
        }
        // `insert` renvoie false si le nom était déjà dans l'ensemble → doublon.
        if !added.insert(name.to_ascii_lowercase()) {
            return Err(format!(
                "Le fichier {name} a été sélectionné plusieurs fois."
            ));
        }
        // Taille raisonnable : ni vide, ni plus de 1 Go.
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
        // Copie dans un `.jar.part` puis renommage : Minecraft ne verra jamais un jar incomplet.
        let temporary = destination.with_extension("jar.part");
        fs::copy(&source, &temporary).map_err(|error| error.to_string())?;
        fs::rename(&temporary, &destination).map_err(|error| error.to_string())?;
    }
    scan_local_mods(&game_dir, &managed)
}

/// Supprime un mod local (jamais un mod du modpack). Renvoie la liste mise à jour.
#[tauri::command]
pub fn remove_local_mod(
    name: String,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    manifest: State<'_, ManifestState>,
) -> Result<Vec<LocalModInfo>, String> {
    // Sécurité : `name` doit être un simple nom de fichier .jar, sans « / » ni « .. »
    // (sinon on pourrait supprimer un fichier hors du dossier mods).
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
