// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Module `commands` : regroupe toutes les fonctions marquées `#[tauri::command]`,
// c'est-à-dire celles que l'interface React peut appeler avec `invoke(...)`.
// Elles sont enregistrées une par une dans `lib.rs` (`generate_handler!`).

pub mod account; //   compte Heretic : connexion, profil, déconnexion, skin
pub mod config; //    lecture / écriture de la configuration générale
pub mod instance; //  création, sélection, suppression des instances de jeu
pub mod launch; //    lancement de Minecraft et gestion de Java
pub mod minecraft; // ping d'un serveur Minecraft pour afficher son statut
pub mod settings; //  page Paramètres (dossier d'installation, mods locaux)
