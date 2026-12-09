// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Structure de la configuration générale du launcher et sa (dé)sérialisation dans `config.json`.

use super::json;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Nom du fichier de configuration, placé dans le dossier `paths.config`.
const FILE_NAME: &str = "config.json";

/// Réglages utilisateur.
/// `Serialize`/`Deserialize` (serde) permettent de convertir la structure en JSON et inversement.
/// `#[serde(default)]` : si un champ manque dans le fichier (ancienne version du launcher),
/// il prend la valeur définie dans `Default` ci-dessous au lieu de provoquer une erreur.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Code de langue de l'interface (« fr », « en »…).
    pub language: String,
    /// Mémoire maximale allouée à Minecraft, en mégaoctets (passée à Java via `-Xmx`).
    pub ram_mb: u32,
    /// Chemin vers un exécutable Java choisi à la main ; `None` = détection automatique.
    pub java_path: Option<String>,
    /// Fermer le launcher une fois le jeu lancé.
    pub close_on_launch: bool,
    /// Identifiant de l'instance (profil de jeu) sélectionnée.
    pub selected_instance: Option<String>,
    /// Dossier d'installation personnalisé ; `None` = dossier par défaut.
    #[serde(default)]
    pub installation_dir: Option<String>,
    /// Identifiant du serveur choisi dans le manifest Heretic.
    #[serde(default)]
    pub selected_server_id: Option<String>,
}

/// Valeurs utilisées au premier lancement ou pour compléter un fichier incomplet.
impl Default for Config {
    fn default() -> Self {
        Self {
            language: "fr".into(),
            ram_mb: 4096, // 4 Go
            java_path: None,
            close_on_launch: false,
            selected_instance: None,
            installation_dir: None,
            selected_server_id: None,
        }
    }
}

impl Config {
    /// Lit `config.json` dans `dir`, ou le crée avec les valeurs par défaut s'il n'existe pas.
    pub fn load_or_create(dir: &Path) -> Result<Self, String> {
        json::load_or_create(&dir.join(FILE_NAME))
    }

    /// Écrit la configuration dans `dir/config.json`.
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        json::save(&dir.join(FILE_NAME), self)
    }
}
