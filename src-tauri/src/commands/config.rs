// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Commandes Tauri pour lire et modifier la configuration générale du launcher (`config.json`).

use crate::storage::{config::Config, paths::AppPaths};
use std::sync::Mutex;
use tauri::State;

/// Renvoie au frontend une copie de la configuration actuellement en mémoire.
/// Appel côté React : `invoke("get_config")`.
#[tauri::command]
pub fn get_config(config: State<'_, Mutex<Config>>) -> Config {
    // On verrouille le Mutex le temps de cloner la config ; le verrou est relâché aussitôt.
    config.lock().unwrap().clone()
}

/// Remplace la configuration par celle envoyée par le frontend.
/// Appel côté React : `invoke("set_config", { newConfig: {...} })`.
#[tauri::command]
pub fn set_config(
    new_config: Config,
    config: State<'_, Mutex<Config>>,
    paths: State<'_, AppPaths>,
) -> Result<(), String> {
    // Verrou sur la config partagée (une erreur ici signifie qu'un autre thread a paniqué).
    let mut current = config.lock().map_err(|error| error.to_string())?;
    // On écrit d'abord sur le disque : si l'écriture échoue, la mémoire n'est pas modifiée
    // et les deux restent cohérentes.
    new_config.save(&paths.config)?;
    // Puis on met à jour la version en mémoire.
    *current = new_config;
    Ok(())
}
