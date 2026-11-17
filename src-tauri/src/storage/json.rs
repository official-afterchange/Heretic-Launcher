use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

fn unique_sibling(file: &Path, suffix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    file.with_file_name(format!("{name}.{suffix}-{}-{nonce}", std::process::id()))
}

fn restore_previous(file: &Path) -> Result<(), String> {
    let Some(parent) = file.parent() else {
        return Ok(());
    };
    let prefix = format!(
        "{}.previous-",
        file.file_name().unwrap_or_default().to_string_lossy()
    );
    let mut candidates = fs::read_dir(parent)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|entry| {
        entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    if let Some(previous) = candidates.pop() {
        fs::rename(previous.path(), file)
            .map_err(|error| format!("Impossible de restaurer {} : {error}", file.display()))?;
    }
    Ok(())
}

pub fn load_or_create<T>(file: &Path) -> Result<T, String>
where
    T: Serialize + DeserializeOwned + Default,
{
    if !file.exists() {
        if let Some(parent) = file.parent() {
            if parent.exists() {
                restore_previous(file)?;
            }
        }
    }
    if file.exists() {
        let raw = fs::read_to_string(file).map_err(|e| e.to_string())?;
        match serde_json::from_str::<T>(&raw) {
            Ok(value) => return Ok(value),
            Err(e) => {
                // JSON cassé : on le garde en .bak au lieu de l'écraser
                eprintln!("{} invalide ({e}), réinitialisation", file.display());
                let backup = unique_sibling(file, "corrupt");
                fs::rename(file, &backup).map_err(|error| {
                    format!(
                        "Impossible de préserver le JSON invalide {} : {error}",
                        file.display()
                    )
                })?;
            }
        }
    }

    let value = T::default();
    save(file, &value)?;
    Ok(value)
}

pub fn save<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let temporary = unique_sibling(file, "tmp");
    fs::write(&temporary, json).map_err(|error| error.to_string())?;
    if !file.exists() {
        return fs::rename(&temporary, file).map_err(|error| {
            let _ = fs::remove_file(&temporary);
            error.to_string()
        });
    }

    let backup = unique_sibling(file, "previous");
    fs::rename(file, &backup).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        error.to_string()
    })?;
    if let Err(error) = fs::rename(&temporary, file) {
        let restore_error = fs::rename(&backup, file).err();
        let _ = fs::remove_file(&temporary);
        return Err(match restore_error {
            Some(restore_error) => {
                format!("{error}; restauration de l’ancien fichier impossible : {restore_error}")
            }
            None => error.to_string(),
        });
    }
    fs::remove_file(backup).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{load_or_create, save};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn atomically_replaces_existing_json_and_keeps_valid_content() {
        let dir = std::env::temp_dir().join(format!(
            "heretic-json-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let file = PathBuf::from(&dir).join("config.json");
        save(&file, &"old value").unwrap();
        save(&file, &"new value").unwrap();
        assert_eq!(load_or_create::<String>(&file).unwrap(), "new value");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn restores_previous_json_if_a_write_was_interrupted() {
        let dir = std::env::temp_dir().join(format!(
            "heretic-json-recovery-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.json.previous-test"),
            serde_json::to_vec("recovered").unwrap(),
        )
        .unwrap();
        assert_eq!(
            load_or_create::<String>(&dir.join("config.json")).unwrap(),
            "recovered"
        );
        assert!(dir.join("config.json").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
