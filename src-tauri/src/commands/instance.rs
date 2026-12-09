// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Commandes Tauri de gestion des instances (profils de jeu) :
// lister, lire la sélectionnée, créer, sélectionner, supprimer.

use crate::storage::{
    config::Config,
    instance::{Instance, slugify},
    paths::AppPaths,
};
use std::sync::Mutex;
use tauri::State;

/// Renvoie toutes les instances installées, triées par nom.
#[tauri::command]
pub fn list_instances(paths: State<'_, AppPaths>) -> Result<Vec<Instance>, String> {
    Instance::list(&paths.profiles)
}

/// Renvoie l'instance actuellement sélectionnée dans la configuration.
#[tauri::command]
pub fn get_selected_instance(
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
) -> Result<Instance, String> {
    // On lit l'id dans la config (le verrou est relâché à la fin de l'instruction).
    let id = config
        .lock()
        .unwrap()
        .selected_instance
        .clone()
        .ok_or("Aucune instance sélectionnée")?;
    Instance::load(&paths.profiles, &id)
}

/// Crée une nouvelle instance ; son id est dérivé du nom (« Mon Pack » → « mon-pack »).
#[tauri::command]
pub fn create_instance(
    name: String,
    minecraft_version: String,
    loader: String,
    paths: State<'_, AppPaths>,
) -> Result<Instance, String> {
    let instance = Instance {
        id: slugify(&name),
        name,
        minecraft_version,
        loader,
        loader_version: None,
        server_address: None,
        // Les fichiers du jeu seront téléchargés au premier lancement.
        installed: false,
        manifest_version: None,
    };
    Instance::create(&paths.profiles, instance)
}

/// Change l'instance sélectionnée et sauvegarde la config.
#[tauri::command]
pub fn select_instance(
    id: String,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
) -> Result<(), String> {
    Instance::load(&paths.profiles, &id)?; // vérifie qu'elle existe
    let mut cfg = config.lock().unwrap();
    cfg.selected_instance = Some(id);
    cfg.save(&paths.config)
}

/// Supprime une instance. Interdit pour l'instance sélectionnée (sinon le launcher
/// se retrouverait sans instance valide).
#[tauri::command]
pub fn delete_instance(
    id: String,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
) -> Result<(), String> {
    if config.lock().unwrap().selected_instance.as_deref() == Some(id.as_str()) {
        return Err("Impossible de supprimer l'instance sélectionnée".into());
    }
    Instance::delete(&paths.profiles, &id)
}
