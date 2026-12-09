// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Instances de jeu (aussi appelées « profils »).
// Une instance = un dossier `profiles/<id>/` contenant un fichier `instance.json`
// qui décrit la version de Minecraft, le mod loader, etc., plus les dossiers de jeu
// (`servers/<serveur>/minecraft/`, un par serveur pour que les données ne se mélangent pas).

use super::json;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Nom du fichier de description dans chaque dossier d'instance.
const FILE_NAME: &str = "instance.json";

/// Contenu de `instance.json`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Instance {
    /// Identifiant = nom du dossier (lettres, chiffres, « - » et « _ » uniquement).
    pub id: String,
    /// Nom affiché dans l'interface.
    pub name: String,
    /// Version de Minecraft, ex. « 1.21.1 ».
    pub minecraft_version: String,
    /// Mod loader : « vanilla », « fabric »…
    pub loader: String,
    /// Version du loader (ex. version de Fabric) ; `None` = dernière / non applicable.
    pub loader_version: Option<String>,
    /// Adresse du serveur à rejoindre automatiquement au lancement.
    pub server_address: Option<String>,
    /// `true` une fois tous les fichiers du jeu téléchargés.
    pub installed: bool,
    /// Version du manifest Heretic avec laquelle l'instance a été installée
    /// (sert à détecter qu'une mise à jour est nécessaire).
    #[serde(default)]
    pub manifest_version: Option<String>,
}

/// Vérifie qu'un identifiant est sans danger pour servir de nom de dossier
/// (empêche par exemple « ../../Windows »).
fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Transforme un nom libre en identifiant : « Mon Pack 1.21 » → « mon-pack-1-21 ».
/// Tout caractère non alphanumérique devient « - », puis on retire les « - » au début et à la fin.
pub fn slugify(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    slug.trim_matches('-').to_string()
}

impl Instance {
    /// Dossier de l'instance : `<instances>/<id>`.
    pub fn dir(instances: &Path, id: &str) -> PathBuf {
        instances.join(id)
    }

    /// Ancien dossier de jeu commun à tous les serveurs (avant l'isolation par serveur).
    pub fn game_dir(&self, instances: &Path) -> PathBuf {
        Self::dir(instances, &self.id).join("minecraft")
    }

    /// Dossier de jeu propre à un serveur : `<instances>/<id>/servers/<serveur>/minecraft`.
    pub fn game_dir_for_server(&self, instances: &Path, server_id: &str) -> PathBuf {
        Self::dir(instances, &self.id)
            .join("servers")
            .join(server_directory_name(server_id))
            .join("minecraft")
    }

    /// Crée le dossier de l'instance et y écrit `instance.json`.
    pub fn create(instances: &Path, instance: Instance) -> Result<Instance, String> {
        if !is_valid_id(&instance.id) {
            return Err("Identifiant d'instance invalide".into());
        }
        let dir = Self::dir(instances, &instance.id);
        if dir.exists() {
            return Err("Une instance avec cet identifiant existe déjà".into());
        }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        json::save(&dir.join(FILE_NAME), &instance)?;
        Ok(instance)
    }

    /// Lit `instance.json` d'une instance existante.
    pub fn load(instances: &Path, id: &str) -> Result<Instance, String> {
        if !is_valid_id(id) {
            return Err("Identifiant d'instance invalide".into());
        }
        let raw = fs::read_to_string(Self::dir(instances, id).join(FILE_NAME))
            .map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    /// Réécrit `instance.json` (après une installation, par exemple).
    pub fn save(&self, instances: &Path) -> Result<(), String> {
        json::save(&Self::dir(instances, &self.id).join(FILE_NAME), self)
    }

    /// Parcourt le dossier des instances et renvoie toutes celles qui sont valides,
    /// triées par nom (sans tenir compte des majuscules).
    pub fn list(instances: &Path) -> Result<Vec<Instance>, String> {
        let mut out = Vec::new();
        for entry in fs::read_dir(instances).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            // On ne s'intéresse qu'aux dossiers.
            if !entry.path().is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            match Self::load(instances, &id) {
                Ok(inst) => out.push(inst),
                // Dossier sans `instance.json` valide : ignoré, sans bloquer les autres.
                Err(e) => eprintln!("Instance « {id} » ignorée : {e}"),
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(out)
    }

    /// Supprime définitivement le dossier de l'instance (mondes compris).
    pub fn delete(instances: &Path, id: &str) -> Result<(), String> {
        if !is_valid_id(id) {
            return Err("Identifiant d'instance invalide".into());
        }
        fs::remove_dir_all(Self::dir(instances, id)).map_err(|e| e.to_string())
    }
}

/// Convertit l'identifiant d'un serveur (venant du manifest, donc d'internet) en nom
/// de dossier sûr : caractères autorisés en minuscules, le reste remplacé par « - »,
/// 64 caractères maximum. Les noms vides, « . » ou « .. » deviennent « default ».
pub fn server_directory_name(server_id: &str) -> String {
    let safe: String = server_id
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(64)
        .collect();
    let safe = safe.trim_matches(['-', '_']).to_owned();
    if safe.is_empty() || safe == "." || safe == ".." {
        "default".into()
    } else {
        safe
    }
}

/// Copie récursive de `source` vers `destination` sans écraser les fichiers existants.
/// `protected_destination` est ignoré s'il se trouve À L'INTÉRIEUR de la source
/// (sinon on copierait le dossier dans lui-même à l'infini).
fn copy_legacy_contents(
    source: &Path,
    destination: &Path,
    protected_destination: &Path,
) -> Result<(), String> {
    if !source.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(source).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        // Ne recopie pas les marqueurs de migration.
        if name.to_string_lossy().starts_with(".heretic-migration-") {
            continue;
        }
        let source_entry = entry.path();
        if source_entry == protected_destination {
            continue;
        }
        let target = destination.join(&name);
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_dir() {
            fs::create_dir_all(&target).map_err(|error| error.to_string())?;
            copy_legacy_contents(&source_entry, &target, protected_destination)?;
        } else if kind.is_file() && !target.exists() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            fs::copy(entry.path(), target).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Copy the old shared client data into the first server's isolated game directory.
/// Source files remain untouched; conflicts keep the destination version. A marker
/// makes successful copies idempotent and avoids rescanning large world folders.
/// (Copie les anciennes données de jeu partagées dans le dossier isolé du premier serveur.
/// La source n'est pas modifiée ; en cas de conflit, la version de destination gagne.
/// Un marqueur évite de refaire la copie — et de reparcourir de gros mondes — à chaque lancement.)
pub fn migrate_legacy_game_dir(source: &Path, destination: &Path) -> Result<(), String> {
    if source == destination {
        fs::create_dir_all(destination).map_err(|error| error.to_string())?;
        return Ok(());
    }
    fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    if !source.exists() {
        return Ok(());
    }
    // Le nom du marqueur dépend du chemin source (via son empreinte SHA-256) :
    // chaque source différente a son propre marqueur.
    let source_key = hex::encode(Sha256::digest(source.to_string_lossy().as_bytes()));
    let destination_parent = destination
        .parent()
        .ok_or_else(|| "Dossier d’installation serveur invalide.".to_string())?;
    let marker = destination_parent.join(format!(".heretic-migration-{source_key}.done"));
    if marker.exists() {
        return Ok(());
    }
    fs::create_dir_all(destination_parent).map_err(|error| error.to_string())?;
    copy_legacy_contents(source, destination, destination)?;
    fs::write(marker, b"complete").map_err(|error| error.to_string())
}

// Tests unitaires (`cargo test`).
#[cfg(test)]
mod server_directory_tests {
    use super::{Instance, migrate_legacy_game_dir, server_directory_name};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "heretic-{label}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    /// Deux serveurs différents, ou deux instances différentes, n'ont jamais le même dossier.
    #[test]
    fn server_game_directories_are_isolated() {
        let instances = PathBuf::from("instances");
        let instance = Instance {
            id: "heretic".into(),
            name: "Heretic".into(),
            minecraft_version: "26.2".into(),
            loader: "fabric".into(),
            loader_version: None,
            server_address: None,
            installed: false,
            manifest_version: None,
        };
        assert_ne!(
            instance.game_dir_for_server(&instances, "main"),
            instance.game_dir_for_server(&instances, "latest")
        );
        let other_profile = Instance {
            id: "another-pack".into(),
            ..instance.clone()
        };
        assert_ne!(
            instance.game_dir_for_server(&instances, "main"),
            other_profile.game_dir_for_server(&instances, "main")
        );
    }

    /// Les mondes sont copiés et la source reste intacte.
    #[test]
    fn migration_copies_legacy_saves_without_removing_source() {
        let root = temp_dir("migration");
        let source = root.join("old-game");
        let destination = root.join("servers").join("main").join("minecraft");
        fs::create_dir_all(source.join("saves/world")).unwrap();
        fs::write(source.join("saves/world/level.dat"), b"world").unwrap();
        migrate_legacy_game_dir(&source, &destination).unwrap();
        assert_eq!(
            fs::read(destination.join("saves/world/level.dat")).unwrap(),
            b"world"
        );
        assert!(source.join("saves/world/level.dat").exists());
        let _ = fs::remove_dir_all(root);
    }

    /// Un identifiant malveillant ne peut pas sortir du dossier prévu.
    #[test]
    fn server_folder_names_are_safe_path_components() {
        assert_eq!(
            server_directory_name("main/../../outside"),
            "main-------outside"
        );
        assert_eq!(server_directory_name(".."), "default");
    }

    /// Fusion : fichiers manquants ajoutés, fichiers existants conservés.
    #[test]
    fn migration_merges_missing_files_when_destination_exists() {
        let root = std::env::temp_dir().join(format!(
            "heretic-merge-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("old");
        let destination = root.join("new");
        fs::create_dir_all(source.join("saves")).unwrap();
        fs::create_dir_all(&destination).unwrap();
        fs::write(source.join("saves/world.dat"), b"world").unwrap();
        fs::write(source.join("options.txt"), b"old options").unwrap();
        fs::write(destination.join("options.txt"), b"new options").unwrap();
        migrate_legacy_game_dir(&source, &destination).unwrap();
        assert_eq!(
            fs::read(destination.join("saves/world.dat")).unwrap(),
            b"world"
        );
        assert_eq!(
            fs::read(destination.join("options.txt")).unwrap(),
            b"new options"
        );
        assert!(source.join("options.txt").exists());
        let _ = fs::remove_dir_all(root);
    }
}
