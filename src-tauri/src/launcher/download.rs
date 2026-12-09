// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Téléchargement de fichiers avec vérification d'intégrité (SHA-1) et écriture atomique.
// Utilisé pour tous les fichiers du jeu : jar client, librairies, assets, mods…

use sha1::{Digest, Sha1};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
// Version asynchrone des fonctions de fichiers : ne bloque pas les autres tâches pendant les I/O.
use tokio::fs;

/// Nom de fichier unique à côté de `dest`, ex. `client.jar.part-<pid>-<nanosecondes>`.
fn unique_sibling(dest: &Path, suffix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = dest.file_name().unwrap_or_default().to_string_lossy();
    dest.with_file_name(format!("{name}.{suffix}-{}-{nonce}", std::process::id()))
}

/// Écrit `bytes` dans `dest` sans jamais laisser un fichier à moitié écrit :
/// écriture dans un `.part` temporaire, puis remplacement par renommage.
/// (Même principe que `storage::json::save`, en version asynchrone.)
pub async fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|error| error.to_string())?;
    }
    // 1) Écriture complète dans le fichier temporaire.
    let temporary = unique_sibling(dest, "part");
    fs::write(&temporary, bytes)
        .await
        .map_err(|error| error.to_string())?;
    // Pas d'ancien fichier : un simple renommage suffit.
    if !dest.exists() {
        return fs::rename(&temporary, dest).await.map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            error.to_string()
        });
    }

    // 2) L'ancien fichier est mis de côté…
    let backup = unique_sibling(dest, "previous");
    fs::rename(dest, &backup).await.map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        error.to_string()
    })?;
    // 3) …le nouveau prend sa place…
    if let Err(error) = fs::rename(&temporary, dest).await {
        // En cas d'échec, on remet l'ancien.
        let restore_error = fs::rename(&backup, dest).await.err();
        let _ = fs::remove_file(&temporary).await;
        return Err(match restore_error {
            Some(restore_error) => {
                format!("{error}; restauration de l’ancien fichier impossible : {restore_error}")
            }
            None => error.to_string(),
        });
    }
    // 4) …et l'ancien est supprimé.
    fs::remove_file(backup)
        .await
        .map_err(|error| error.to_string())
}

/// Calcule l'empreinte SHA-1 d'un fichier, en hexadécimal.
async fn sha1_of(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).await.map_err(|e| e.to_string())?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

/// Télécharge `url` vers `dest`.
/// Si `sha1` est fourni : le fichier existant est conservé s'il a la bonne empreinte,
/// et le fichier téléchargé est rejeté s'il ne correspond pas.
/// Si `sha1` est `None` : un fichier déjà présent n'est jamais retéléchargé.
pub async fn download_file(
    client: &reqwest::Client,
    url: &str,
    dest: &Path,
    sha1: Option<&str>,
) -> Result<(), String> {
    // Déjà présent et valide : rien à faire
    if dest.exists() {
        match sha1 {
            Some(expected) if sha1_of(dest).await?.eq_ignore_ascii_case(expected) => return Ok(()),
            Some(_) => {} // hash différent : on retélécharge
            None => return Ok(()),
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| e.to_string())?;
    }

    // Téléchargement complet en mémoire.
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        // Code HTTP 4xx/5xx → erreur.
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    // Vérifie l'intégrité AVANT d'écrire sur le disque.
    if let Some(expected) = sha1 {
        let actual = hex::encode(Sha1::digest(&bytes));
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!("Hash invalide pour {url}"));
        }
    }

    write_atomic(dest, &bytes).await
}
