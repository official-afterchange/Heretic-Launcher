// ============================================================================
//  Fichier généré par Claude (Anthropic), via Claude Code.
//  Créé dans le commit 5d46435 « feat(auth): add Heretic IDP login,
//  authenticated launch and server news » (30/11/2026).
// ============================================================================

//! Téléchargement et vérification de l'agent Java authlib-injector.
//! https://github.com/yushijinhun/authlib-injector
//!
//! authlib-injector est un petit `.jar` chargé par Java au démarrage de Minecraft
//! (option `-javaagent:`). Il remplace à la volée les adresses des serveurs Mojang
//! par celles de Heretic IDP : c'est ce qui permet de jouer avec un compte Heretic.

use std::path::{Path, PathBuf};

use serde::Deserialize;
// SHA-256 : empreinte qui permet de vérifier que le fichier téléchargé n'a pas été altéré.
use sha2::{Digest, Sha256};
use tauri::AppHandle;

use crate::{
    launcher::{download::write_atomic, prepare::emit},
    storage::paths::AppPaths,
};

/// Fichier JSON officiel qui décrit la dernière version publiée.
const LATEST_URL: &str = "https://authlib-injector.yushi.moe/artifact/latest.json";

/// Contenu de `latest.json` (seuls les champs utiles sont lus).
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

/// Construit le nom du fichier local, ex. `authlib-injector-1.2.5.jar`.
/// Sécurité : la version vient d'internet, on refuse tout caractère qui pourrait
/// servir à sortir du dossier (« / », « .. » combinés à « / », etc.).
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

/// `true` si le fichier existe et que son SHA-256 correspond à `expected` (casse ignorée).
async fn sha256_matches(path: &Path, expected: &str) -> bool {
    match tokio::fs::read(path).await {
        Ok(bytes) => hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected),
        // Fichier absent ou illisible.
        Err(_) => false,
    }
}

/// Jar déjà téléchargé le plus récent, utilisé si le site d'authlib-injector est injoignable.
async fn cached_jar(dir: &Path) -> Option<PathBuf> {
    // `?` sur un `Option` : renvoie `None` immédiatement en cas d'échec.
    let mut entries = tokio::fs::read_dir(dir).await.ok()?;
    // Meilleur candidat trouvé : (date de modification, chemin).
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        // Ignore tout ce qui n'est pas un jar authlib-injector.
        if !(name.starts_with("authlib-injector-") && name.ends_with(".jar")) {
            continue;
        }
        let modified = entry.metadata().await.ok()?.modified().ok()?;
        // Garde le fichier le plus récemment modifié.
        if newest.as_ref().is_none_or(|(time, _)| modified > *time) {
            newest = Some((modified, path));
        }
    }
    newest.map(|(_, path)| path)
}

/// Récupère la dernière version, la télécharge si elle n'est pas déjà présente,
/// vérifie son SHA-256 et supprime les anciennes versions.
async fn download_latest(
    app: &AppHandle,
    client: &reqwest::Client,
    dir: &Path,
) -> Result<PathBuf, String> {
    // 1) Lit `latest.json` pour connaître la version, l'URL et l'empreinte attendue.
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

    // 2) Si le bon fichier est déjà sur le disque (même empreinte), inutile de retélécharger.
    let destination = dir.join(jar_name(&artifact.version)?);
    if sha256_matches(&destination, &artifact.checksums.sha256).await {
        return Ok(destination);
    }

    // 3) Sécurité : on n'accepte qu'un téléchargement en HTTPS.
    let url = reqwest::Url::parse(&artifact.download_url).map_err(|error| error.to_string())?;
    if url.scheme() != "https" {
        return Err("URL de téléchargement d'authlib-injector non sécurisée.".into());
    }
    // Informe l'interface de l'étape en cours (affiché dans la barre de progression).
    emit(
        app,
        "auth",
        format!("Téléchargement d'authlib-injector {}…", artifact.version),
    );
    // 4) Téléchargement complet en mémoire (le fichier fait quelques centaines de Ko).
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
    // 5) Vérifie l'empreinte AVANT d'écrire : un fichier corrompu ou modifié est rejeté.
    if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(&artifact.checksums.sha256) {
        return Err("La vérification SHA-256 d'authlib-injector a échoué.".into());
    }
    // 6) Écriture « atomique » : jamais de fichier à moitié écrit en cas de coupure.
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
                // Erreur ignorée : un vieux fichier restant n'est pas grave.
                let _ = tokio::fs::remove_file(path).await;
            }
        }
    }
    Ok(destination)
}

/// Renvoie le chemin d'un authlib-injector vérifié, en le téléchargeant si besoin.
/// Appelée juste avant chaque lancement du jeu.
pub async fn ensure(app: &AppHandle, paths: &AppPaths) -> Result<PathBuf, String> {
    // Les jars sont rangés dans `<cache>/authlib-injector/`.
    let dir = paths.cache.join("authlib-injector");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|error| error.to_string())?;
    // Client HTTP dédié avec un délai plus long (120 s) que celui de l'authentification,
    // car il sert à télécharger un fichier.
    let client = reqwest::Client::builder()
        .user_agent(concat!("Heretic Launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|error| error.to_string())?;

    match download_latest(app, &client, &dir).await {
        Ok(path) => Ok(path),
        // Hors ligne ou site en panne : on se rabat sur la dernière version déjà téléchargée.
        // S'il n'y en a aucune, on renvoie l'erreur d'origine.
        Err(error) => cached_jar(&dir)
            .await
            .ok_or_else(|| format!("Impossible de récupérer authlib-injector : {error}")),
    }
}

// Tests unitaires (`cargo test`).
#[cfg(test)]
mod tests {
    use super::jar_name;

    /// Une version normale donne le bon nom ; une version dangereuse ou vide est refusée.
    #[test]
    fn builds_safe_jar_names() {
        assert_eq!(jar_name("1.2.5").unwrap(), "authlib-injector-1.2.5.jar");
        assert!(jar_name("../evil").is_err());
        assert!(jar_name("").is_err());
    }
}
