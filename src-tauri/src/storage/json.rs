// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Lecture / écriture « sûres » de fichiers JSON.
//
// Problème résolu : si le PC plante ou que le launcher est tué PENDANT l'écriture d'un
// fichier, celui-ci peut se retrouver vide ou à moitié écrit, et la config est perdue.
// Solution :
//   1. on écrit d'abord dans un fichier temporaire à côté (`config.json.tmp-...`) ;
//   2. on renomme l'ancien fichier en `config.json.previous-...` (copie de secours) ;
//   3. on renomme le temporaire en `config.json` (un renommage est quasi instantané) ;
//   4. on supprime la copie de secours.
// Si le processus est interrompu entre 2 et 3, `load_or_create` retrouve la copie
// `previous` au démarrage suivant et la restaure.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Construit un nom de fichier unique dans le même dossier que `file`,
/// ex. `config.json.tmp-<pid>-<nanosecondes>`. Le numéro de processus et l'heure
/// en nanosecondes garantissent qu'aucune autre écriture n'utilise le même nom.
fn unique_sibling(file: &Path, suffix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    file.with_file_name(format!("{name}.{suffix}-{}-{nonce}", std::process::id()))
}

/// Si `file` a disparu à cause d'une écriture interrompue, remet en place
/// la copie `file.previous-...` la plus récente.
fn restore_previous(file: &Path) -> Result<(), String> {
    let Some(parent) = file.parent() else {
        return Ok(());
    };
    // Préfixe recherché, ex. « config.json.previous- ».
    let prefix = format!(
        "{}.previous-",
        file.file_name().unwrap_or_default().to_string_lossy()
    );
    // Liste toutes les copies de secours présentes dans le dossier.
    let mut candidates = fs::read_dir(parent)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .collect::<Vec<_>>();
    // Trie de la plus ancienne à la plus récente…
    candidates.sort_by_key(|entry| {
        entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
    });
    // …et restaure la dernière (`pop` prend le dernier élément).
    if let Some(previous) = candidates.pop() {
        fs::rename(previous.path(), file)
            .map_err(|error| format!("Impossible de restaurer {} : {error}", file.display()))?;
    }
    Ok(())
}

/// Lit le fichier JSON et le convertit en `T`.
/// - Fichier absent : tente de restaurer une copie de secours, sinon crée la valeur par défaut.
/// - Fichier illisible (JSON cassé) : le met de côté en `.corrupt-...` et repart de la valeur par défaut.
/// `T` doit pouvoir être lu/écrit en JSON (`Serialize`/`DeserializeOwned`) et avoir une valeur par défaut.
pub fn load_or_create<T>(file: &Path) -> Result<T, String>
where
    T: Serialize + DeserializeOwned + Default,
{
    // Le fichier n'existe pas mais son dossier oui : peut-être une écriture interrompue.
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
            // Cas normal : on renvoie la valeur lue.
            Ok(value) => return Ok(value),
            Err(e) => {
                // JSON cassé : on le garde en .bak au lieu de l'écraser
                // (nom réel : `<fichier>.corrupt-<pid>-<horodatage>`), pour pouvoir l'inspecter.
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

    // Arrivé ici : pas de fichier exploitable → on écrit la valeur par défaut et on la renvoie.
    let value = T::default();
    save(file, &value)?;
    Ok(value)
}

/// Écrit `value` en JSON lisible (indenté) dans `file`, de manière atomique (voir l'explication en haut).
pub fn save<T: Serialize>(file: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    // Crée le dossier parent s'il n'existe pas encore.
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    // Étape 1 : écriture complète dans un fichier temporaire.
    let temporary = unique_sibling(file, "tmp");
    fs::write(&temporary, json).map_err(|error| error.to_string())?;
    // Premier enregistrement (pas d'ancien fichier) : un simple renommage suffit.
    if !file.exists() {
        return fs::rename(&temporary, file).map_err(|error| {
            // En cas d'échec, on nettoie le temporaire.
            let _ = fs::remove_file(&temporary);
            error.to_string()
        });
    }

    // Étape 2 : l'ancien fichier devient la copie de secours.
    let backup = unique_sibling(file, "previous");
    fs::rename(file, &backup).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        error.to_string()
    })?;
    // Étape 3 : le temporaire prend la place du vrai fichier.
    if let Err(error) = fs::rename(&temporary, file) {
        // Échec : on remet l'ancien fichier en place pour ne rien perdre.
        let restore_error = fs::rename(&backup, file).err();
        let _ = fs::remove_file(&temporary);
        return Err(match restore_error {
            Some(restore_error) => {
                format!("{error}; restauration de l’ancien fichier impossible : {restore_error}")
            }
            None => error.to_string(),
        });
    }
    // Étape 4 : tout s'est bien passé, la copie de secours ne sert plus.
    fs::remove_file(backup).map_err(|error| error.to_string())
}

// Tests unitaires (`cargo test`) : ils travaillent dans un dossier temporaire du système.
#[cfg(test)]
mod tests {
    use super::{load_or_create, save};
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    /// Deux sauvegardes successives : la seconde valeur doit être lue,
    /// et il ne doit rester qu'UN fichier (aucun temporaire ni copie oubliés).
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

    /// Simule une écriture interrompue : seul `config.json.previous-test` existe.
    /// Le chargement doit le restaurer en `config.json`.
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
