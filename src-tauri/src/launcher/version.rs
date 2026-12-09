// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Lecture des métadonnées de versions Minecraft (Mojang) et des profils Fabric.
//
// Pour lancer une version de Minecraft, il faut son « JSON de version » (ex. `1.21.1.json`)
// qui décrit : la classe Java principale, le jar client à télécharger, les librairies,
// l'index des assets et les arguments à passer à Java et au jeu.
// Mojang publie la liste de toutes les versions dans un manifest global (MANIFEST_URL).
// Pour Fabric, on récupère un « profil » qui s'ajoute par-dessus le JSON vanilla.

use super::download::download_file;
use crate::storage::paths::AppPaths;
use serde::Deserialize;
use std::collections::HashMap;
use tokio::fs;

/// Manifest officiel de Mojang listant toutes les versions du jeu.
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Manifest Mojang : `{ "versions": [ { "id": "1.21.1", "url": "...", "sha1": "..." }, ... ] }`.
#[derive(Deserialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
struct ManifestEntry {
    id: String,
    /// Adresse du JSON de cette version.
    url: String,
    sha1: String,
}

// On ne déclare que ce dont on a besoin pour l'instant, serde ignore le reste
/// JSON d'une version (ex. `1.21.1.json`).
#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct VersionMeta {
    pub id: String,
    /// Classe Java à exécuter (ex. `net.minecraft.client.main.Main`).
    pub main_class: String,
    /// Référence vers l'index des assets (sons, textures…).
    pub asset_index: AssetIndexRef,
    /// Jar client à télécharger.
    pub downloads: Downloads,
    /// Librairies Java nécessaires (LWJGL, Netty, etc.).
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// Arguments modernes (versions 1.13+), séparés entre jeu et JVM.
    #[serde(default)]
    pub arguments: VersionArguments,
    /// Ancien format d'arguments (versions < 1.13) : une seule chaîne avec des espaces.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Downloads {
    pub client: Artifact,
}

/// Un fichier téléchargeable avec son empreinte et sa taille.
#[derive(Deserialize, Clone, Debug)]
pub struct Artifact {
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AssetIndexRef {
    /// Identifiant de l'index (ex. « 17 »), utilisé comme nom de fichier.
    pub id: String,
    pub url: String,
    pub sha1: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct VersionArguments {
    /// Arguments passés au jeu (après la classe principale).
    #[serde(default)]
    pub game: Vec<VersionArgument>,
    /// Arguments passés à la machine virtuelle Java (avant la classe principale).
    #[serde(default)]
    pub jvm: Vec<VersionArgument>,
}

/// Un argument est soit un simple texte, soit un objet conditionnel
/// (ex. « ajouter `-XstartOnFirstThread` seulement sur macOS »).
/// `untagged` : serde essaie chaque variante jusqu'à ce qu'une corresponde au JSON.
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum VersionArgument {
    Plain(String),
    Conditional(ConditionalArgument),
}

/// La valeur d'un argument conditionnel peut être un texte ou une liste de textes.
#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ArgumentValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone, Debug)]
pub struct ConditionalArgument {
    /// Règles à respecter pour que l'argument s'applique.
    #[serde(default)]
    pub rules: Vec<Rule>,
    pub value: ArgumentValue,
}

/// Règle Mojang : `action` vaut « allow » ou « disallow », et s'applique si l'OS
/// et/ou les « features » (ex. mode démo, résolution personnalisée) correspondent.
#[derive(Deserialize, Clone, Debug)]
pub struct Rule {
    pub action: String,
    pub os: Option<RuleOs>,
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct RuleOs {
    /// « windows », « osx » ou « linux ».
    pub name: Option<String>,
    /// « x86 », « x86_64 », « arm64 »…
    pub arch: Option<String>,
}

/// Une librairie Java. Deux formats coexistent :
/// - Mojang : tout est dans `downloads` (chemin, URL, sha1).
/// - Fabric/Maven : seulement `name` (« groupe:artefact:version ») + `url` du dépôt Maven.
#[derive(Deserialize, Clone, Debug)]
pub struct Library {
    /// Coordonnées Maven, ex. `org.ow2.asm:asm:9.7.1`.
    pub name: String,
    /// Racine du dépôt Maven (format Fabric).
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub downloads: Option<LibraryDownloads>,
    /// Règles d'OS (ex. librairie réservée à macOS).
    pub rules: Option<Vec<Rule>>,
    /// Anciennes versions : nom du « classifier » natif par OS (ex. `natives-windows`).
    pub natives: Option<HashMap<String, String>>,
    /// Fichiers à exclure lors de l'extraction des natives (ex. `META-INF/`).
    pub extract: Option<ExtractRules>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LibraryDownloads {
    /// Le jar principal de la librairie.
    pub artifact: Option<LibraryArtifact>,
    /// Variantes (notamment les jars de bibliothèques natives par OS).
    #[serde(default)]
    pub classifiers: HashMap<String, LibraryArtifact>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct LibraryArtifact {
    /// Chemin relatif dans le dossier `libraries/`.
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ExtractRules {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Index des assets : nom logique (ex. `minecraft/sounds/ambient/cave1.ogg`) → objet.
#[derive(Deserialize)]
pub struct AssetIndex {
    pub objects: HashMap<String, AssetObject>,
}

/// Un asset est stocké sous son empreinte : `assets/objects/<2 premiers caractères>/<hash>`.
#[derive(Deserialize, Clone)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

// --- Réponses de l'API Fabric (meta.fabricmc.net) ---

#[derive(Deserialize)]
struct FabricLoaderVersion {
    loader: FabricLoaderInfo,
}

#[derive(Deserialize)]
struct FabricLoaderInfo {
    version: String,
    /// `true` pour une version stable, `false` pour une bêta/alpha.
    #[serde(default)]
    stable: bool,
}

/// Profil Fabric : remplace la classe principale et ajoute des arguments et des librairies.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FabricProfile {
    main_class: String,
    #[serde(default)]
    arguments: VersionArguments,
    #[serde(default)]
    libraries: Vec<Library>,
}

/// Détermine quelle version du loader Fabric utiliser pour une version de Minecraft.
/// Garde `requested_version` si elle existe, sinon prend la dernière version stable.
pub async fn resolve_fabric_loader_version(
    client: &reqwest::Client,
    minecraft_version: &str,
    requested_version: Option<&str>,
) -> Result<String, String> {
    // Liste des loaders compatibles avec cette version de Minecraft (du plus récent au plus ancien).
    let url = format!("https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}");
    let versions: Vec<FabricLoaderVersion> = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("Impossible de récupérer les versions Fabric : {error}"))?
        .error_for_status()
        .map_err(|error| format!("Réponse invalide du service Fabric : {error}"))?
        .json()
        .await
        .map_err(|error| format!("Liste des versions Fabric invalide : {error}"))?;

    select_fabric_loader_version(&versions, requested_version).ok_or_else(|| {
        format!("Aucune version Fabric disponible pour Minecraft {minecraft_version}.")
    })
}

/// Logique de choix (séparée pour être testable sans réseau) :
/// 1. la version demandée si elle figure dans la liste ;
/// 2. sinon la première version stable ;
/// 3. sinon la toute première version de la liste ;
/// 4. `None` si la liste est vide.
fn select_fabric_loader_version(
    versions: &[FabricLoaderVersion],
    requested_version: Option<&str>,
) -> Option<String> {
    if let Some(requested) = requested_version
        .map(str::trim)
        .filter(|version| !version.is_empty())
    {
        if let Some(match_found) = versions
            .iter()
            .find(|entry| entry.loader.version == requested)
        {
            return Some(match_found.loader.version.clone());
        }
    }

    versions
        .iter()
        .find(|entry| entry.loader.stable)
        .or_else(|| versions.first())
        .map(|entry| entry.loader.version.clone())
}

/// Télécharge le profil Fabric et le fusionne dans le JSON vanilla `meta` :
/// classe principale remplacée, arguments et librairies ajoutés à la suite.
pub async fn apply_fabric_profile(
    client: &reqwest::Client,
    meta: &mut VersionMeta,
    minecraft_version: &str,
    loader_version: &str,
) -> Result<(), String> {
    let url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{minecraft_version}/{loader_version}/profile/json"
    );
    let profile: FabricProfile = client
        .get(url)
        .send()
        .await
        .map_err(|error| {
            format!("Impossible de récupérer le profil Fabric {loader_version} : {error}")
        })?
        .error_for_status()
        .map_err(|error| format!("Profil Fabric {loader_version} indisponible : {error}"))?
        .json()
        .await
        .map_err(|error| format!("Profil Fabric invalide : {error}"))?;

    // La classe principale de Fabric (KnotClient) charge les mods puis démarre Minecraft.
    meta.main_class = profile.main_class;
    meta.arguments.game.extend(profile.arguments.game);
    meta.arguments.jvm.extend(profile.arguments.jvm);
    meta.libraries.extend(profile.libraries);
    Ok(())
}

// Tests unitaires (`cargo test`) : vérifient la lecture des réponses Fabric et le choix de version.
#[cfg(test)]
mod tests {
    use super::{
        FabricLoaderInfo, FabricLoaderVersion, FabricProfile, select_fabric_loader_version,
    };

    /// Un profil Fabric type est correctement lu, y compris des librairies sans sha1/size.
    #[test]
    fn parses_fabric_profile_libraries_and_arguments() {
        let profile: FabricProfile = serde_json::from_str(
            r#"{
                "mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
                "arguments":{"game":[],"jvm":["-DFabricMcEmu= net.minecraft.client.main.Main "]},
                "libraries":[
                    {"name":"org.ow2.asm:asm:9.7.1","url":"https://maven.fabricmc.net/","sha1":"abc123","size":126093},
                    {"name":"net.fabricmc:intermediary:1.20.1","url":"https://maven.fabricmc.net/"}
                ]
            }"#,
        ).unwrap();

        assert_eq!(
            profile.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(profile.arguments.jvm.len(), 1);
        assert_eq!(profile.libraries.len(), 2);
        assert_eq!(profile.libraries[0].sha1.as_deref(), Some("abc123"));
        assert_eq!(profile.libraries[1].size, None);
    }

    #[test]
    fn parses_fabric_loader_version_response() {
        let versions: Vec<FabricLoaderVersion> =
            serde_json::from_str(r#"[{"loader":{"version":"0.16.10","stable":true}}]"#).unwrap();
        assert!(versions[0].loader.stable);
        assert_eq!(versions[0].loader.version, "0.16.10");
    }

    /// Une version demandée qui n'existe pas → on retombe sur la version stable.
    #[test]
    fn falls_back_when_manifest_version_is_not_a_fabric_loader_version() {
        let versions = vec![
            FabricLoaderVersion {
                loader: FabricLoaderInfo {
                    version: "0.20.1".into(),
                    stable: true,
                },
            },
            FabricLoaderVersion {
                loader: FabricLoaderInfo {
                    version: "0.21.0-alpha.1".into(),
                    stable: false,
                },
            },
        ];
        assert_eq!(
            select_fabric_loader_version(&versions, Some("0.161.0+26.2")),
            Some("0.20.1".into()),
        );
    }

    /// Une version demandée qui existe est conservée.
    #[test]
    fn keeps_an_available_manifest_loader_version() {
        let versions = vec![FabricLoaderVersion {
            loader: FabricLoaderInfo {
                version: "0.20.1".into(),
                stable: true,
            },
        }];
        assert_eq!(
            select_fabric_loader_version(&versions, Some("0.20.1")),
            Some("0.20.1".into()),
        );
    }
}

/// Renvoie le JSON de la version `mc_version`, depuis le cache local si possible,
/// sinon en le téléchargeant via le manifest Mojang.
pub async fn fetch_version_meta(
    client: &reqwest::Client,
    paths: &AppPaths,
    mc_version: &str,
) -> Result<VersionMeta, String> {
    // Emplacement en cache : `versions/<version>/<version>.json`.
    let local = paths
        .versions
        .join(mc_version)
        .join(format!("{mc_version}.json"));

    // Déjà en cache et lisible : pas besoin du réseau
    if let Ok(raw) = fs::read_to_string(&local).await {
        if let Ok(meta) = serde_json::from_str::<VersionMeta>(&raw) {
            return Ok(meta);
        }
    }

    // Sinon : on télécharge le manifest global de Mojang…
    let manifest: Manifest = client
        .get(MANIFEST_URL)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    // …on y cherche la version demandée…
    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == mc_version)
        .ok_or_else(|| format!("Version Minecraft inconnue : {mc_version}"))?;

    // …on télécharge son JSON (vérifié par SHA-1) dans le cache…
    download_file(client, &entry.url, &local, Some(&entry.sha1)).await?;

    // …et on le relit depuis le disque.
    let raw = fs::read_to_string(&local)
        .await
        .map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}
