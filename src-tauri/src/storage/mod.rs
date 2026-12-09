// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Module `storage` : tout ce qui est stocké sur le disque de l'utilisateur.

pub mod config; //   fichier `config.json` (langue, RAM, Java, instance sélectionnée…)
pub mod instance; // instances de jeu (un dossier + un `instance.json` par profil)
pub mod json; //     fonctions génériques pour lire/écrire du JSON de façon sûre
pub mod paths; //    calcul et création de l'arborescence des dossiers du launcher
