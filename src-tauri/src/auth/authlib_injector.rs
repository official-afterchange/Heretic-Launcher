//! Téléchargement et vérification de l'agent Java authlib-injector.
//! https://github.com/yushijinhun/authlib-injector

use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

use crate::{
    launcher::{download::write_atomic, prepare::emit},
    storage::paths::AppPaths,
};

const LATEST_URL: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";

#[derive(Deserialize)]
struct Artifact {
    version: String,
    download_url: String,
    checksums: Checksums,
}

#[derive(Deserialize)]
struct Checksums {
    sha256: String,
}

fn jar_name(version: &str) -> Result<String, String> {
    if version.is_empty()
        || !version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return Err(format!("Version d'authlib-injector invalide : {version}"));
    }
    Ok(format!("authlib-injector-{version}.jar"))
}

async fn sha256_matches(path: &Path, expected: &str) -> bool {
    match tokio::fs::read(path).await {
        Ok(bytes) => hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected),
        Err(_) => false,
    }
}

/// Jar déjà téléchargé le plus récent, utilisé si le site d'authlib-injector est injoignable.
async fn cached_jar(dir: &Path) -> Option<PathBuf> {
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("authlib-injector-") && name.ends_with(".jar")) {
            continue;
        }
        let modified = entry.metadata().await.ok()?.modified().ok()?;
        if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
            newest = Some((modified, path));
        }
    }
    newest.map(|(_, path)| path)
}

async fn download_latest(
    app: &AppHandle,
    client: &reqwest::Client,
    dir: &Path,
) -> Result<PathBuf, String> {
    let artifact: Artifact = client
        .get(LATEST_URL)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| format!("Réponse authlib-injector invalide : {error}"))?;

    let destination = dir.join(jar_name(&artifact.version)?);
    if sha256_matches(&destination, &artifact.checksums.sha256).await {
        return Ok(destination);
    }

    let url = reqwest::Url::parse(&artifact.download_url).map_err(|error| error.to_string())?;
    if url.scheme() != "https" {
        return Err("URL de téléchargement d'authlib-injector non sécurisée.".into());
    }
    emit(
        app,
        "auth",
        format!("Téléchargement d'authlib-injector {}…", artifact.version),
    );
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .bytes()
        .await
        .map_err(|error| error.to_string())?;
    if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(&artifact.checksums.sha256) {
        return Err("La vérification SHA-256 d'authlib-injector a échoué.".into());
    }
    write_atomic(&destination, &bytes).await?;

    // Supprime les anciennes versions.
    if let Ok(mut entries) = tokio::fs::read_dir(dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path != destination
                && name.starts_with("authlib-injector-")
                && name.ends_with(".jar")
            {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
    }
    Ok(destination)
}

/// Renvoie le chemin d'un authlib-injector vérifié, en le téléchargeant si besoin.
pub async fn ensure(app: &AppHandle, paths: &AppPaths) -> Result<PathBuf, String> {
    let dir = paths.cache.join("authlib-injector");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|error| error.to_string())?;
    let client = reqwest::Client::builder()
        .user_agent(concat!("Heretic Launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?;

    match download_latest(app, &client, &dir).await {
        Ok(path) => Ok(path),
        Err(error) => cached_jar(&dir)
            .await
            .ok_or_else(|| format!("Impossible de récupérer authlib-injector : {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::jar_name;

    #[test]
    fn builds_safe_jar_names() {
        assert_eq!(jar_name("1.2.5").unwrap(), "authlib-injector-1.2.5.jar");
        assert!(jar_name("../evil").is_err());
        assert!(jar_name("").is_err());
    }
}
