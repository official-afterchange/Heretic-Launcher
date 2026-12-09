// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Arborescence des dossiers du launcher et migration depuis l'ancienne organisation.
//
// Organisation actuelle (sous Windows, <racine> = %APPDATA%\<nom-de-l-app>) :
//   <racine>/
//     profiles/                 instances de jeu (une par dossier)
//     cache/minecraft/
//       versions/               jars et JSON de versions Minecraft
//       libraries/              librairies Java partagées
//       assets/                 sons, textures, langues…
//     runtimes/java/            Java téléchargé automatiquement
//     logs/launcher/            journaux du launcher et du jeu
//     state/                    données internes (session, manifest en cache, marqueurs)
//     config/                   config.json
//
// Les anciennes versions du launcher rangeaient tout à plat dans <racine> ;
// les fonctions `migrate_*` déplacent ces données une seule fois vers la nouvelle organisation.

use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

use super::instance::{Instance, migrate_legacy_game_dir, server_directory_name};

/// Tous les chemins utiles, calculés une fois au démarrage et partagés via l'état Tauri.
#[derive(Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub profiles: PathBuf,
    pub cache: PathBuf,
    pub versions: PathBuf,
    pub libraries: PathBuf,
    pub assets: PathBuf,
    pub java: PathBuf,
    pub logs: PathBuf,
    pub state: PathBuf,
    pub config: PathBuf,
    pub manifest_cache: PathBuf,
}

/// Copie récursivement `source` dans `destination`, mais uniquement les fichiers
/// qui n'existent pas déjà à l'arrivée (jamais d'écrasement).
fn copy_tree_missing(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            // Sous-dossier : on recommence à l'intérieur (récursion).
            copy_tree_missing(&from, &to)?;
        } else if file_type.is_file() && !to.exists() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(from, to)?;
        }
    }
    Ok(())
}

/// Move legacy data when possible. If a move is not possible, copy only missing
/// files and leave the source in place so migration never overwrites player data.
/// (Déplace les anciennes données si possible. Sinon, copie seulement les fichiers
/// manquants et laisse la source en place : la migration n'écrase jamais rien.)
fn migrate_directory(source: &Path, destination: &Path) -> io::Result<()> {
    // Rien à migrer.
    if !source.exists() || source == destination {
        return Ok(());
    }
    // Cas d'un simple fichier (ex. manifest.json) : on le déplace s'il n'existe pas déjà à l'arrivée.
    if source.is_file() {
        if destination.exists() {
            return Ok(());
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        return fs::rename(source, destination);
    }
    // Cas d'un dossier : si la destination n'existe pas, un renommage déplace tout d'un coup.
    if !destination.exists() {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::rename(source, destination).is_ok() {
            return Ok(());
        }
    }
    // Sinon (destination déjà présente ou renommage impossible, ex. autre disque) : fusion prudente.
    copy_tree_missing(source, destination)
}

/// The legacy log directory is an ancestor of its new location; move its
/// children individually to avoid trying to move the directory into itself.
/// (L'ancien dossier `logs/` CONTIENT le nouveau `logs/launcher/` : on ne peut pas le
/// déplacer dans lui-même, donc on déplace ses éléments un par un.)
fn migrate_legacy_logs(old_logs: &Path, new_logs: &Path) -> io::Result<()> {
    if !old_logs.exists() {
        return Ok(());
    }
    fs::create_dir_all(new_logs)?;
    for entry in fs::read_dir(old_logs)? {
        let entry = entry?;
        // On saute le nouveau dossier lui-même.
        if entry.file_name() == "launcher" {
            continue;
        }
        let source = entry.path();
        let target = new_logs.join(entry.file_name());
        if target.exists() {
            // Déjà présent : on complète seulement les dossiers, sans écraser.
            if entry.file_type()?.is_dir() {
                copy_tree_missing(&source, &target)?;
            }
        } else if fs::rename(&source, &target).is_err() {
            // Déplacement impossible : on copie à la place.
            if entry.file_type()?.is_dir() {
                copy_tree_missing(&source, &target)?;
            } else {
                fs::copy(&source, &target)?;
            }
        }
    }
    Ok(())
}

/// Exécute `migrate_directory` une seule fois dans la vie de l'installation :
/// un fichier marqueur `state/layout-v2-<key>.done` est créé après réussite.
fn migrate_once(state: &Path, key: &str, source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(state)?;
    let marker = state.join(format!("layout-v2-{key}.done"));
    if marker.exists() {
        return Ok(());
    }
    migrate_directory(source, destination)?;
    fs::write(marker, b"complete")
}

/// Même principe que `migrate_once`, pour les journaux.
fn migrate_logs_once(state: &Path, old_logs: &Path, new_logs: &Path) -> io::Result<()> {
    fs::create_dir_all(state)?;
    let marker = state.join("layout-v2-logs.done");
    if marker.exists() {
        return Ok(());
    }
    migrate_legacy_logs(old_logs, new_logs)?;
    fs::write(marker, b"complete")
}

impl AppPaths {
    /// Calcule tous les chemins (sans rien créer sur le disque).
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        // Identifiant défini dans tauri.conf.json, ex. « com.heretic.heretic-launcher ».
        let identifier = &app.config().identifier;
        // Retain the prior root name so upgrades do not relocate the whole app tree.
        // (On ne garde que la dernière partie après le dernier « . » comme nom de dossier,
        // comme les versions précédentes, pour ne pas déplacer toutes les données.)
        let app_name = identifier.rsplit('.').next().unwrap_or(identifier);
        // Dossier de données de l'utilisateur (sous Windows : %APPDATA%).
        let root = app
            .path()
            .data_dir()
            .map_err(|error| error.to_string())?
            .join(app_name);
        let cache = root.join("cache").join("minecraft");
        let state = root.join("state");

        Ok(Self {
            profiles: root.join("profiles"),
            versions: cache.join("versions"),
            libraries: cache.join("libraries"),
            assets: cache.join("assets"),
            java: root.join("runtimes").join("java"),
            logs: root.join("logs").join("launcher"),
            manifest_cache: state.join("manifest.json"),
            config: root.join("config"),
            // `root`, `cache`, `state` sont placés en dernier car ils sont « déplacés »
            // dans la structure : on ne peut plus les utiliser après.
            root,
            cache,
            state,
        })
    }

    /// Crée tous les dossiers et effectue les migrations nécessaires.
    /// Renvoie `true` si le dossier racine n'existait pas (premier lancement).
    pub fn ensure(&self) -> io::Result<bool> {
        let first_launch = !self.root.exists();
        fs::create_dir_all(&self.root)?;

        // Idempotently reorganize the previous flat AppData tree.
        // (Réorganise l'ancienne arborescence « à plat » ; sans effet si déjà fait.)
        migrate_once(
            &self.state,
            "profiles",
            &self.root.join("instances"),
            &self.profiles,
        )?;
        migrate_once(
            &self.state,
            "versions",
            &self.root.join("versions"),
            &self.versions,
        )?;
        migrate_once(
            &self.state,
            "libraries",
            &self.root.join("libraries"),
            &self.libraries,
        )?;
        migrate_once(
            &self.state,
            "assets",
            &self.root.join("assets"),
            &self.assets,
        )?;
        migrate_once(&self.state, "java", &self.root.join("java"), &self.java)?;
        migrate_once(
            &self.state,
            "manifest",
            &self.root.join("manifest.json"),
            &self.manifest_cache,
        )?;
        migrate_logs_once(&self.state, &self.root.join("logs"), &self.logs)?;

        // Crée chaque dossier s'il manque (sans erreur s'il existe déjà).
        for directory in [
            &self.root,
            &self.profiles,
            &self.cache,
            &self.versions,
            &self.libraries,
            &self.assets,
            &self.java,
            &self.logs,
            &self.state,
            &self.config,
        ] {
            fs::create_dir_all(directory)?;
        }
        Ok(first_launch)
    }

    /// Dossier de jeu (« .minecraft ») d'une instance pour un serveur donné.
    /// Utilise le dossier d'installation personnalisé s'il est défini, sinon `profiles/`.
    pub fn client_game_dir(
        &self,
        instance: &Instance,
        server_id: &str,
        installation_root: Option<&Path>,
    ) -> PathBuf {
        instance.game_dir_for_server(installation_root.unwrap_or(&self.profiles), server_id)
    }

    /// Avant l'isolation par serveur, toutes les données de jeu (mondes, options, mods…)
    /// étaient dans un seul dossier. On les copie dans le dossier du PREMIER serveur
    /// pour que le joueur retrouve ses affaires. Les autres serveurs partent d'un dossier vide.
    pub fn migrate_legacy_client_data(
        &self,
        instance: &Instance,
        server_id: &str,
        installation_root: Option<&Path>,
        destination: &Path,
        is_first_server: bool,
    ) -> Result<(), String> {
        if !is_first_server {
            return std::fs::create_dir_all(destination).map_err(|error| error.to_string());
        }

        // 1) Ancien dossier `profiles/<instance>/minecraft`.
        migrate_legacy_game_dir(&instance.game_dir(&self.profiles), destination)?;
        if let Some(root) = installation_root {
            // 2) Ancien dossier par serveur directement sous le dossier d'installation personnalisé.
            let old_server_dir = root
                .join("servers")
                .join(server_directory_name(server_id))
                .join("minecraft");
            migrate_legacy_game_dir(&old_server_dir, destination)?;
            // 3) Données de jeu posées directement à la racine du dossier personnalisé :
            // on ne migre que si on y reconnaît des éléments typiques de Minecraft.
            if [
                "saves",
                "mods",
                "options.txt",
                "resourcepacks",
                "screenshots",
            ]
            .iter()
            .any(|entry| root.join(entry).exists())
            {
                migrate_legacy_game_dir(root, destination)?;
            }
        }
        std::fs::create_dir_all(destination).map_err(|error| error.to_string())
    }
}

// Tests unitaires (`cargo test`).
#[cfg(test)]
mod tests {
    use super::{migrate_directory, migrate_legacy_logs};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    /// Dossier temporaire unique pour chaque test.
    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "heretic-paths-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    /// `instances/` est déplacé vers `profiles/` avec son contenu, et l'ancien dossier disparaît.
    #[test]
    fn migrates_old_directory_into_canonical_tree() {
        let root = temp_dir();
        let old = root.join("instances");
        let target = root.join("profiles");
        fs::create_dir_all(old.join("pack/minecraft/saves/world")).unwrap();
        fs::write(old.join("pack/minecraft/saves/world/level.dat"), b"world").unwrap();
        migrate_directory(&old, &target).unwrap();
        assert_eq!(
            fs::read(target.join("pack/minecraft/saves/world/level.dat")).unwrap(),
            b"world"
        );
        assert!(!old.exists());
        let _ = fs::remove_dir_all(root);
    }

    /// En cas de conflit, le fichier déjà présent à la destination est conservé.
    #[test]
    fn merge_does_not_overwrite_existing_files() {
        let root = temp_dir();
        let old = root.join("old");
        let target = root.join("target");
        fs::create_dir_all(&old).unwrap();
        fs::create_dir_all(&target).unwrap();
        fs::write(old.join("conflict.txt"), b"old").unwrap();
        fs::write(target.join("conflict.txt"), b"new").unwrap();
        fs::write(old.join("other.txt"), b"keep").unwrap();
        migrate_directory(&old, &target).unwrap();
        assert_eq!(fs::read(target.join("conflict.txt")).unwrap(), b"new");
        assert_eq!(fs::read(target.join("other.txt")).unwrap(), b"keep");
        assert!(old.join("conflict.txt").exists());
        let _ = fs::remove_dir_all(root);
    }

    /// `logs/` → `logs/launcher/` sans boucle infinie.
    #[test]
    fn migrates_old_logs_without_recursing_into_destination() {
        let root = temp_dir();
        let old_logs = root.join("logs");
        let target = old_logs.join("launcher");
        fs::create_dir_all(&old_logs).unwrap();
        fs::write(old_logs.join("heretic-stdout.log"), b"log").unwrap();
        migrate_legacy_logs(&old_logs, &target).unwrap();
        assert_eq!(fs::read(target.join("heretic-stdout.log")).unwrap(), b"log");
        let _ = fs::remove_dir_all(root);
    }
}
