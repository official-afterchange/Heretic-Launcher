use sha1::{Digest, Sha1};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::fs;

fn unique_sibling(dest: &Path, suffix: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = dest.file_name().unwrap_or_default().to_string_lossy();
    dest.with_file_name(format!("{name}.{suffix}-{}-{nonce}", std::process::id()))
}

pub async fn write_atomic(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|error| error.to_string())?;
    }
    let temporary = unique_sibling(dest, "part");
    fs::write(&temporary, bytes)
        .await
        .map_err(|error| error.to_string())?;
    if !dest.exists() {
        return fs::rename(&temporary, dest).await.map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            error.to_string()
        });
    }

    let backup = unique_sibling(dest, "previous");
    fs::rename(dest, &backup).await.map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        error.to_string()
    })?;
    if let Err(error) = fs::rename(&temporary, dest).await {
        let restore_error = fs::rename(&backup, dest).await.err();
        let _ = fs::remove_file(&temporary).await;
        return Err(match restore_error {
            Some(restore_error) => {
                format!("{error}; restauration de l’ancien fichier impossible : {restore_error}")
            }
            None => error.to_string(),
        });
    }
    fs::remove_file(backup)
        .await
        .map_err(|error| error.to_string())
}

async fn sha1_of(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).await.map_err(|e| e.to_string())?;
    Ok(hex::encode(Sha1::digest(&bytes)))
}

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

    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    if let Some(expected) = sha1 {
        let actual = hex::encode(Sha1::digest(&bytes));
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!("Hash invalide pour {url}"));
        }
    }

    write_atomic(dest, &bytes).await
}
