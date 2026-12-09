// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Installation complète d'une version de Minecraft avant son lancement.
//
// Étapes de `prepare()` (fonction principale, en bas du fichier) :
//   1. récupérer le JSON de la version (et le profil Fabric si besoin) ;
//   2. télécharger le jar client ;
//   3. télécharger les librairies Java et extraire les bibliothèques natives ;
//   4. télécharger les assets (sons, textures, traductions…) ;
//   5. marquer l'instance comme installée.
// À chaque étape, un événement « launch-progress » est envoyé à l'interface.

use std::{
    collections::HashSet,
    fs::{self, File},
    io,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

// Outils pour traiter des tâches asynchrones en parallèle (téléchargement des assets).
use futures_util::{
    TryStreamExt,
    stream::{self, StreamExt},
};
use serde::Serialize;
// `Emitter` apporte `app.emit(...)` : envoi d'un événement au frontend.
use tauri::{AppHandle, Emitter};
// Lecture d'archives ZIP (un .jar est un ZIP).
use zip::ZipArchive;

use super::{
    download::download_file,
    version::{
        AssetIndex, Library, Rule, VersionMeta, apply_fabric_profile, fetch_version_meta,
        resolve_fabric_loader_version,
    },
};
use crate::storage::{instance::Instance, paths::AppPaths};

/// Message de progression envoyé à l'interface.
#[derive(Clone, Serialize)]
pub struct Progress {
    /// Étape en cours (« metadata », « client », « libraries », « assets », « ready »…).
    pub step: &'static str,
    /// Texte lisible affiché au joueur.
    pub message: String,
}

/// Envoie un événement « launch-progress » à la fenêtre ; le frontend l'écoute avec `listen(...)`.
/// Les erreurs d'envoi sont ignorées (la progression n'est qu'informative).
pub fn emit(app: &AppHandle, step: &'static str, message: impl Into<String>) {
    let _ = app.emit(
        "launch-progress",
        Progress {
            step,
            message: message.into(),
        },
    );
}

/// Résultat de la préparation : tout ce qu'il faut pour construire la ligne de commande Java.
pub struct Prepared {
    pub instance: Instance,
    pub meta: VersionMeta,
    /// Chemin du jar client Minecraft.
    pub client_jar: PathBuf,
    /// Dossier de jeu (mondes, options, mods…).
    pub game_dir: PathBuf,
    /// Tous les jars de librairies (formeront le « classpath »).
    pub libraries: Vec<PathBuf>,
    /// Dossier où ont été extraites les bibliothèques natives (.dll).
    pub natives_dir: PathBuf,
    pub assets_dir: PathBuf,
}

/// Vérifie qu'un chemin venant d'un fichier téléchargé est bien relatif et « normal » :
/// pas de `..`, pas de chemin absolu, pas de lettre de lecteur. Empêche d'écrire hors du dossier prévu.
fn safe_relative_path(path: &str) -> Result<PathBuf, String> {
    let path = Path::new(path);
    if path
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err(format!("Chemin de dépendance invalide : {path:?}"));
    }
    Ok(path.to_path_buf())
}

/// Vérifie que le fichier a exactement la taille annoncée (contrôle supplémentaire au SHA-1).
async fn verify_size(path: &Path, expected: u64, label: &str) -> Result<(), String> {
    let actual = tokio::fs::metadata(path)
        .await
        .map_err(|e| e.to_string())?
        .len();
    if actual != expected {
        return Err(format!(
            "Taille incorrecte pour {label} : attendu {expected} octets, reçu {actual}"
        ));
    }
    Ok(())
}

/// Indique si UNE règle Mojang concerne la machine actuelle (OS, architecture, options).
fn rule_matches(rule: &Rule) -> bool {
    if let Some(os) = &rule.os {
        // `std::env::consts::OS` vaut « windows », « linux » ou « macos ».
        if let Some(name) = &os.name {
            if name != std::env::consts::OS {
                return false;
            }
        }
        // Compare simplement 64 bits / 32 bits.
        if let Some(arch) = &os.arch {
            let is_64_bit = cfg!(target_pointer_width = "64");
            if arch.contains("64") != is_64_bit {
                return false;
            }
        }
    }

    // Les fonctionnalités conditionnelles du launcher officiel sont désactivées
    // pour ce profil local hors ligne (demo, résolution personnalisée, etc.).
    if let Some(features) = &rule.features {
        if features.values().any(|required| *required) {
            return false;
        }
    }
    true
}

/// Applique une liste de règles Mojang : pas de règles = autorisé.
/// Sinon, on part de « interdit » et la DERNIÈRE règle qui correspond décide (allow/disallow).
pub fn rules_allow(rules: Option<&Vec<Rule>>) -> bool {
    let Some(rules) = rules else { return true };
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

/// Anciennes versions : nom du classifier natif Windows, ex. `natives-windows-${arch}` → `natives-windows-64`.
fn windows_native_classifier(library: &Library) -> Option<String> {
    let template = library.natives.as_ref()?.get("windows")?;
    let arch = if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    };
    Some(template.replace("${arch}", arch))
}

/// Extrait le contenu d'une archive ZIP/JAR dans `destination`,
/// en ignorant les chemins commençant par l'un des préfixes `excludes` (ex. `META-INF/`).
pub fn extract_archive(
    archive_path: &Path,
    destination: &Path,
    excludes: &[String],
) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;
    fs::create_dir_all(destination).map_err(|e| e.to_string())?;

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        // `enclosed_name` renvoie `None` pour un chemin dangereux (« ../ », absolu) :
        // protection contre la faille « Zip Slip ».
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        if excludes.iter().any(|prefix| relative.starts_with(prefix)) {
            continue;
        }
        let output = destination.join(relative);
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut target = File::create(output).map_err(|e| e.to_string())?;
        io::copy(&mut entry, &mut target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Télécharge toutes les librairies de la version et extrait les natives.
/// Renvoie (liste des jars pour le classpath, dossier des natives).
async fn prepare_libraries(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &AppPaths,
    meta: &VersionMeta,
) -> Result<(Vec<PathBuf>, PathBuf), String> {
    let mut classpath = Vec::new();
    // Dossier des natives : `versions/<id>/<id>-natives`.
    let natives_dir = paths
        .versions
        .join(&meta.id)
        .join(format!("{}-natives", meta.id));
    tokio::fs::create_dir_all(&natives_dir)
        .await
        .map_err(|e| e.to_string())?;
    // Archives déjà extraites (évite d'extraire deux fois la même).
    let mut extracted = HashSet::new();

    for library in &meta.libraries {
        // Librairie réservée à un autre OS : ignorée.
        if !rules_allow(library.rules.as_ref()) {
            continue;
        }
        // Pas de section `downloads` : format Maven (librairies Fabric).
        let Some(downloads) = &library.downloads else {
            if library.url.is_some() {
                classpath.push(prepare_maven_library(client, paths, library).await?);
            }
            continue;
        };

        // Format Mojang : le jar principal.
        let mut has_artifact = false;
        if let Some(artifact) = &downloads.artifact {
            let relative = safe_relative_path(&artifact.path)?;
            let destination = paths.libraries.join(relative);
            download_file(client, &artifact.url, &destination, Some(&artifact.sha1))
                .await
                .map_err(|error| format!("Bibliothèque {} : {error}", library.name))?;
            verify_size(&destination, artifact.size, &library.name).await?;
            classpath.push(destination);
            has_artifact = true;
        }

        // Cas mixte : `downloads` sans artifact mais avec une URL Maven.
        if !has_artifact && library.url.is_some() {
            classpath.push(prepare_maven_library(client, paths, library).await?);
        }

        // Anciennes versions : bibliothèques natives Windows à extraire (.dll de LWJGL…).
        if let Some(classifier) = windows_native_classifier(library) {
            if let Some(artifact) = downloads.classifiers.get(&classifier) {
                let relative = safe_relative_path(&artifact.path)?;
                let archive = paths.libraries.join(relative);
                download_file(client, &artifact.url, &archive, Some(&artifact.sha1))
                    .await
                    .map_err(|error| format!("Natives de {} : {error}", library.name))?;
                verify_size(&archive, artifact.size, &library.name).await?;
                // `insert` renvoie true seulement la première fois.
                if extracted.insert(archive.clone()) {
                    let excludes = library
                        .extract
                        .as_ref()
                        .map(|rules| rules.exclude.as_slice())
                        .unwrap_or(&[]);
                    extract_archive(&archive, &natives_dir, excludes)?;
                }
            }
        }
    }

    emit(
        app,
        "libraries",
        format!("{} bibliothèques Minecraft prêtes.", classpath.len()),
    );
    Ok((classpath, natives_dir))
}

/// Convertit des coordonnées Maven en chemin de fichier dans un dépôt Maven.
/// `groupe:artefact:version[:classifier][@extension]`
/// ex. `net.fabricmc:fabric-loader:0.16.10` → `net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar`
fn maven_artifact_path(coordinate: &str) -> Result<PathBuf, String> {
    // Sépare l'extension éventuelle après « @ » (par défaut « jar »).
    let (coordinate, extension) = coordinate
        .split_once('@')
        .map_or((coordinate, "jar"), |(coordinate, extension)| {
            (coordinate, extension)
        });
    let parts: Vec<_> = coordinate.split(':').collect();
    // 3 parties (groupe, artefact, version) ou 4 (+ classifier), aucune vide.
    if !(3..=4).contains(&parts.len())
        || parts.iter().any(|part| part.is_empty())
        || extension.is_empty()
    {
        return Err(format!("Coordonnées Maven invalides : {coordinate}"));
    }

    // Les « . » du groupe deviennent des dossiers : net.fabricmc → net/fabricmc.
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts
        .get(3)
        .map(|value| format!("-{value}"))
        .unwrap_or_default();
    let filename = format!("{artifact}-{version}{classifier}.{extension}");
    let path = PathBuf::from(group)
        .join(artifact)
        .join(version)
        .join(filename);
    // Vérification finale contre les chemins dangereux (ex. groupe « .. »).
    safe_relative_path(&path.to_string_lossy())
}

/// Télécharge une librairie au format Maven (URL du dépôt + coordonnées).
async fn prepare_maven_library(
    client: &reqwest::Client,
    paths: &AppPaths,
    library: &Library,
) -> Result<PathBuf, String> {
    let base_url = library.url.as_deref().unwrap_or_default();
    let relative = maven_artifact_path(&library.name)?;
    let destination = paths.libraries.join(&relative);
    // Sous Windows, le chemin utilise « \ » ; une URL a besoin de « / ».
    let url_path = relative.to_string_lossy().replace('\\', "/");
    let url = format!("{}/{}", base_url.trim_end_matches('/'), url_path);
    download_file(client, &url, &destination, library.sha1.as_deref())
        .await
        .map_err(|error| format!("Bibliothèque {} : {error}", library.name))?;
    if let Some(size) = library.size {
        verify_size(&destination, size, &library.name).await?;
    }
    Ok(destination)
}

/// Télécharge l'index des assets puis tous les assets (plusieurs milliers de petits fichiers),
/// 8 en parallèle, en informant l'interface de la progression.
async fn prepare_assets(
    app: &AppHandle,
    client: &reqwest::Client,
    paths: &AppPaths,
    meta: &VersionMeta,
) -> Result<PathBuf, String> {
    // 1) L'index : `assets/indexes/<id>.json`.
    let index_path = paths
        .assets
        .join("indexes")
        .join(format!("{}.json", meta.asset_index.id));
    download_file(
        client,
        &meta.asset_index.url,
        &index_path,
        Some(&meta.asset_index.sha1),
    )
    .await?;
    let index_bytes = tokio::fs::read(&index_path)
        .await
        .map_err(|e| e.to_string())?;
    let index: AssetIndex = serde_json::from_slice(&index_bytes).map_err(|e| e.to_string())?;
    let total = index.objects.len();
    // Compteur partagé entre les téléchargements parallèles (Arc + atomique, sans verrou).
    let completed = Arc::new(AtomicUsize::new(0));
    let assets_root = paths.assets.clone();
    let progress_app = app.clone();

    emit(
        app,
        "assets",
        format!("Téléchargement des ressources Minecraft (0/{total})…"),
    );
    // 2) Crée une tâche asynchrone par asset…
    stream::iter(index.objects.into_iter().map(|(_, object)| {
        // Chaque tâche reçoit ses propres copies (clones bon marché : ce sont des pointeurs partagés).
        let client = client.clone();
        let assets_root = assets_root.clone();
        let completed = completed.clone();
        let app = progress_app.clone();
        async move {
            // Les assets sont rangés par les 2 premiers caractères de leur hash : `objects/ab/abcdef…`.
            let prefix = object
                .hash
                .get(..2)
                .ok_or_else(|| "Hash d’asset invalide".to_string())?;
            let destination = assets_root.join("objects").join(prefix).join(&object.hash);
            let url = format!(
                "https://resources.download.minecraft.net/{}/{}",
                prefix, object.hash
            );
            // Le nom du fichier EST son SHA-1 : on s'en sert directement pour la vérification.
            download_file(&client, &url, &destination, Some(&object.hash)).await?;
            let actual_size = tokio::fs::metadata(&destination)
                .await
                .map_err(|e| e.to_string())?
                .len();
            if actual_size != object.size {
                return Err(format!("Taille incorrecte pour l’asset {}", object.hash));
            }
            // Incrémente le compteur ; on n'envoie un message que tous les 25 fichiers
            // (et au dernier) pour ne pas inonder l'interface d'événements.
            let count = completed.fetch_add(1, Ordering::Relaxed) + 1;
            if count == total || count % 25 == 0 {
                emit(
                    &app,
                    "assets",
                    format!("Téléchargement des ressources Minecraft ({count}/{total})…"),
                );
            }
            Ok::<(), String>(())
        }
    }))
    // …en exécute au plus 8 en même temps…
    .buffer_unordered(8)
    // …et s'arrête à la première erreur.
    .try_collect::<Vec<_>>()
    .await?;

    Ok(paths.assets.clone())
}

/// Installe tout ce qui est nécessaire pour lancer `instance`.
/// `installation_dir` : dossier de jeu à utiliser (sinon l'ancien dossier par défaut de l'instance).
pub async fn prepare(
    app: &AppHandle,
    paths: &AppPaths,
    mut instance: Instance,
    installation_dir: Option<&Path>,
) -> Result<Prepared, String> {
    // Seuls vanilla et Fabric sont gérés pour l'instant (pas Forge/NeoForge/Quilt).
    let loader = instance.loader.trim().to_ascii_lowercase();
    if loader != "vanilla" && loader != "fabric" {
        return Err(format!(
            "Loader « {} » pas encore supporté",
            instance.loader
        ));
    }

    let client = reqwest::Client::builder()
        .user_agent("heretic-launcher")
        .build()
        .map_err(|e| e.to_string())?;

    // --- Étape 1 : métadonnées de la version ---
    emit(
        app,
        "metadata",
        "Récupération des informations de la version…",
    );
    let mut meta = fetch_version_meta(&client, paths, &instance.minecraft_version).await?;
    if loader == "fabric" {
        let requested_loader_version = instance.loader_version.clone();
        // Choisit la version de Fabric réellement disponible.
        let loader_version = resolve_fabric_loader_version(
            &client,
            &instance.minecraft_version,
            instance.loader_version.as_deref(),
        )
        .await?;
        // Si la version demandée n'existait pas, on prévient le joueur de la substitution.
        if let Some(requested) = requested_loader_version
            .as_deref()
            .filter(|requested| !requested.trim().is_empty() && requested.trim() != loader_version)
        {
            emit(
                app,
                "metadata",
                format!(
                    "Fabric {} indisponible pour Minecraft {}; utilisation de Fabric {}.",
                    requested, instance.minecraft_version, loader_version
                ),
            );
        }
        emit(
            app,
            "metadata",
            format!("Préparation de Fabric {loader_version}…"),
        );
        // Fusionne le profil Fabric dans le JSON vanilla.
        apply_fabric_profile(
            &client,
            &mut meta,
            &instance.minecraft_version,
            &loader_version,
        )
        .await?;
        instance.loader_version = Some(loader_version);
    }

    // --- Étape 2 : jar client ---
    emit(app, "client", "Téléchargement du client Minecraft…");
    let client_jar = paths
        .versions
        .join(&meta.id)
        .join(format!("{}.jar", meta.id));
    download_file(
        &client,
        &meta.downloads.client.url,
        &client_jar,
        Some(&meta.downloads.client.sha1),
    )
    .await?;
    verify_size(&client_jar, meta.downloads.client.size, "client Minecraft").await?;

    // --- Étapes 3 et 4 : librairies + natives, puis assets ---
    let (libraries, natives_dir) = prepare_libraries(app, &client, paths, &meta).await?;
    let assets_dir = prepare_assets(app, &client, paths, &meta).await?;
    // Dossier de jeu : celui fourni, sinon l'ancien dossier par défaut de l'instance.
    let game_dir = installation_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| instance.game_dir(&paths.profiles));
    tokio::fs::create_dir_all(&game_dir)
        .await
        .map_err(|e| e.to_string())?;

    // --- Étape 5 : l'instance est marquée installée et sauvegardée ---
    instance.installed = true;
    instance.save(&paths.profiles)?;
    emit(app, "ready", "Minecraft est prêt à démarrer.");
    Ok(Prepared {
        instance,
        meta,
        client_jar,
        game_dir,
        libraries,
        natives_dir,
        assets_dir,
    })
}

// Tests unitaires (`cargo test`).
#[cfg(test)]
mod tests {
    use super::maven_artifact_path;
    use std::path::Path;

    /// Coordonnées simples et avec classifier + extension.
    #[test]
    fn resolves_maven_coordinates_to_repository_paths() {
        assert_eq!(
            maven_artifact_path("net.fabricmc:fabric-loader:0.16.10").unwrap(),
            Path::new("net/fabricmc/fabric-loader/0.16.10/fabric-loader-0.16.10.jar"),
        );
        assert_eq!(
            maven_artifact_path("org.example:library:1.2.3:natives-windows@zip").unwrap(),
            Path::new("org/example/library/1.2.3/library-1.2.3-natives-windows.zip"),
        );
    }

    /// Chemin malveillant ou coordonnées incomplètes refusés.
    #[test]
    fn rejects_invalid_maven_coordinates() {
        assert!(maven_artifact_path("../escape:library:1.0").is_err());
        assert!(maven_artifact_path("library:1.0").is_err());
    }
}
