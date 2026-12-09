// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Point d'entrée du binaire (l'exécutable du launcher).
// Toute la logique est dans la bibliothèque `heretic_launcher_lib` (fichier `lib.rs`) :
// ce découpage est imposé par Tauri pour pouvoir partager le même code avec les cibles mobiles.

// Prevents additional console window on Windows in release, DO NOT REMOVE!!
// (En release, on compile en sous-système "windows" : aucune fenêtre de console noire
// ne s'ouvre derrière le launcher. En debug, la console reste pour voir les println!.)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Délègue tout au démarrage défini dans `lib.rs::run()`.
    heretic_launcher_lib::run()
}
