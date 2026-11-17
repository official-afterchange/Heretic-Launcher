use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

use super::instance::{Instance, migrate_legacy_game_dir, server_directory_name};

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

fn copy_tree_missing(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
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
fn migrate_directory(source: &Path, destination: &Path) -> io::Result<()> {
    if !source.exists() || source == destination {
        return Ok(());
    }
    if source.is_file() {
        if destination.exists() {
            return Ok(());
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        return fs::rename(source, destination);
    }
    if !destination.exists() {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::rename(source, destination).is_ok() {
            return Ok(());
        }
    }
    copy_tree_missing(source, destination)
}

/// The legacy log directory is an ancestor of its new location; move its
/// children individually to avoid trying to move the directory into itself.
fn migrate_legacy_logs(old_logs: &Path, new_logs: &Path) -> io::Result<()> {
    if !old_logs.exists() {
        return Ok(());
    }
    fs::create_dir_all(new_logs)?;
    for entry in fs::read_dir(old_logs)? {
        let entry = entry?;
        if entry.file_name() == "launcher" {
            continue;
        }
        let source = entry.path();
        let target = new_logs.join(entry.file_name());
        if target.exists() {
            if entry.file_type()?.is_dir() {
                copy_tree_missing(&source, &target)?;
            }
        } else if fs::rename(&source, &target).is_err() {
            if entry.file_type()?.is_dir() {
                copy_tree_missing(&source, &target)?;
            } else {
                fs::copy(&source, &target)?;
            }
        }
    }
    Ok(())
}

fn migrate_once(state: &Path, key: &str, source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(state)?;
    let marker = state.join(format!("layout-v2-{key}.done"));
    if marker.exists() {
        return Ok(());
    }
    migrate_directory(source, destination)?;
    fs::write(marker, b"complete")
}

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
    pub fn new(app: &AppHandle) -> Result<Self, String> {
        let identifier = &app.config().identifier;
        // Retain the prior root name so upgrades do not relocate the whole app tree.
        let app_name = identifier.rsplit('.').next().unwrap_or(identifier);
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
            root,
            cache,
            state,
        })
    }

    pub fn ensure(&self) -> io::Result<bool> {
        let first_launch = !self.root.exists();
        fs::create_dir_all(&self.root)?;

        // Idempotently reorganize the previous flat AppData tree.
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

    pub fn client_game_dir(
        &self,
        instance: &Instance,
        server_id: &str,
        installation_root: Option<&Path>,
    ) -> PathBuf {
        instance.game_dir_for_server(installation_root.unwrap_or(&self.profiles), server_id)
    }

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

        migrate_legacy_game_dir(&instance.game_dir(&self.profiles), destination)?;
        if let Some(root) = installation_root {
            let old_server_dir = root
                .join("servers")
                .join(server_directory_name(server_id))
                .join("minecraft");
            migrate_legacy_game_dir(&old_server_dir, destination)?;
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

#[cfg(test)]
mod tests {
    use super::{migrate_directory, migrate_legacy_logs};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "heretic-paths-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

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
