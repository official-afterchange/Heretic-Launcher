// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Manifest Heretic : fichier JSON publié par le serveur Heretic qui décrit le modpack,
// la liste des serveurs, et pour chacun la version de Minecraft, le loader, Java, les mods
// et les actualités (news). Le launcher s'en sert pour créer/mettre à jour l'instance automatiquement.
//
// Principe d'« héritage » : chaque réglage peut être défini au niveau du serveur ;
// s'il est absent, on utilise celui défini au niveau du modpack.

use std::{path::Path, sync::Mutex, time::Duration};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::storage::{
    config::Config,
    instance::{Instance, slugify},
    json,
    paths::AppPaths,
};

/// URL par défaut du manifest : celle du `.env` au moment de la compilation (intégrée par build.rs),
/// sinon l'API locale de test. Surchargée au lancement par `HERETIC_MANIFEST_URL`.
const DEFAULT_MANIFEST_URL: &str = match option_env!("HERETIC_MANIFEST_URL_BUILD") {
    Some(url) => url,
    None => "http://localhost:81/api/manifest",
};

/// Valeur pouvant être écrite en texte (`"26.2"`) ou en nombre (`26.2`) dans le JSON.
/// `untagged` : serde essaie chaque forme.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ManifestValue {
    String(String),
    Number(serde_json::Number),
}

impl ManifestValue {
    /// Renvoie la valeur sous forme de texte, quelle que soit sa forme d'origine.
    pub fn as_string(&self) -> String {
        match self {
            Self::String(value) => value.clone(),
            Self::Number(value) => value.to_string(),
        }
    }
}

/// Racine du manifest.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LauncherManifest {
    /// Version du manifest (un hash) : change à chaque modification → réinstallation.
    pub version: String,
    pub modpack: ModpackManifest,
    /// Actualités globales (format libre, transmis tel quel à l'interface).
    #[serde(default)]
    pub news: serde_json::Value,
    #[serde(default)]
    pub count: usize,
    /// Mods au niveau racine (ancien format).
    #[serde(default)]
    pub mods: Vec<ModManifest>,
}

/// Description du modpack et de ses réglages par défaut.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModpackManifest {
    pub id: ManifestValue,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    /// Réglages par défaut, hérités par les serveurs qui ne les redéfinissent pas.
    #[serde(default)]
    pub minecraft: Option<MinecraftManifest>,
    #[serde(default)]
    pub loader: Option<LoaderManifest>,
    #[serde(default)]
    pub java: Option<JavaManifest>,
    /// Liste des serveurs (format multi-serveur actuel).
    #[serde(default)]
    pub servers: Vec<ServerManifest>,
    /// Serveur unique (ancien format, utilisé si `servers` est vide).
    #[serde(default)]
    pub server: Option<ServerManifest>,
    // Compatibilité avec les anciens manifests qui fournissaient une adresse aplatie.
    #[serde(default)]
    pub server_address: Option<String>,
    #[serde(default)]
    pub mods: Vec<ModManifest>,
}

/// Un serveur jouable.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServerManifest {
    /// Identifiant unique (sert aussi de nom de dossier).
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// Adresse (`address` est le champ moderne, `ip` l'ancien).
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    /// Réglages propres à ce serveur (sinon hérités du modpack).
    #[serde(default)]
    pub minecraft: Option<MinecraftManifest>,
    #[serde(default)]
    pub loader: Option<LoaderManifest>,
    #[serde(default)]
    pub java: Option<JavaManifest>,
    /// Actualités de ce serveur (affichées sur la page d'accueil).
    #[serde(default)]
    pub news: serde_json::Value,
    #[serde(default)]
    pub mods: Vec<ModManifest>,
}

impl ModpackManifest {
    /// Trouve le serveur `server_id` ; à défaut, le premier de la liste.
    /// Ancien format (pas de liste) : renvoie le serveur unique.
    pub fn find_server(&self, server_id: Option<&str>) -> Option<&ServerManifest> {
        if self.servers.is_empty() {
            return self.server.as_ref();
        }
        server_id
            .and_then(|id| self.servers.iter().find(|server| server.id == id))
            .or_else(|| self.servers.first())
    }

    // Les quatre fonctions suivantes appliquent l'héritage : réglage du serveur s'il existe,
    // sinon réglage du modpack. (`'a` = durée de vie : le résultat emprunte `self` ou `server`.)

    /// Version de Minecraft pour ce serveur.
    pub fn minecraft_for<'a>(
        &'a self,
        server: Option<&'a ServerManifest>,
    ) -> Option<&'a MinecraftManifest> {
        server
            .and_then(|server| server.minecraft.as_ref())
            .or(self.minecraft.as_ref())
    }

    /// Loader (vanilla/fabric) pour ce serveur.
    pub fn loader_for<'a>(
        &'a self,
        server: Option<&'a ServerManifest>,
    ) -> Option<&'a LoaderManifest> {
        server
            .and_then(|server| server.loader.as_ref())
            .or(self.loader.as_ref())
    }

    /// Version de Java requise pour ce serveur.
    pub fn java_for<'a>(&'a self, server: Option<&'a ServerManifest>) -> Option<&'a JavaManifest> {
        server
            .and_then(|server| server.java.as_ref())
            .or(self.java.as_ref())
    }

    /// Mods pour ce serveur : sa propre liste si elle n'est pas vide, sinon celle du modpack.
    pub fn mods_for<'a>(&'a self, server: Option<&'a ServerManifest>) -> &'a [ModManifest] {
        server
            .filter(|server| !server.mods.is_empty())
            .map(|server| server.mods.as_slice())
            .unwrap_or(&self.mods)
    }

    /// Construit l'adresse complète « hôte:port » du serveur, en gérant IPv4, noms de domaine
    /// et IPv6 (qui doit être entre crochets quand on ajoute un port). `None` = pas d'adresse.
    pub fn server_address(&self, server: Option<&ServerManifest>) -> Option<String> {
        let server = server.or(self.server.as_ref());
        if let Some(server) = server {
            let address = server.address.as_deref().or(server.ip.as_deref())?.trim();
            if address.is_empty() {
                return None;
            }
            // IPv6 déjà entre crochets : on garde le port s'il est présent, sinon on l'ajoute.
            if address.starts_with('[') {
                let suffix = address
                    .split_once(']')
                    .map(|(_, suffix)| suffix)
                    .unwrap_or_default();
                if suffix
                    .strip_prefix(':')
                    .is_some_and(|port| port.parse::<u16>().is_ok())
                {
                    return Some(address.to_owned());
                }
                return Some(format!("{address}:{}", server.port.unwrap_or(25565)));
            }
            let colon_count = address.matches(':').count();
            // « hôte:port » déjà complet.
            if colon_count == 1 {
                if let Some((_, port)) = address.rsplit_once(':') {
                    if port.parse::<u16>().is_ok() {
                        return Some(address.to_owned());
                    }
                }
            }
            // IPv6 brute : on l'entoure de crochets avant d'ajouter le port.
            if colon_count > 1 {
                return Some(format!("[{address}]:{}", server.port.unwrap_or(25565)));
            }
            // Hôte sans port : port du manifest ou 25565 par défaut.
            if colon_count == 0 {
                return Some(format!("{address}:{}", server.port.unwrap_or(25565)));
            }
            // Un « : » mais port invalide.
            return None;
        }
        // Très ancien format : adresse directement dans le modpack.
        self.server_address.clone()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MinecraftManifest {
    pub version: ManifestValue,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LoaderManifest {
    /// « type » est un mot réservé en Rust, d'où le renommage.
    #[serde(rename = "type")]
    pub loader_type: String,
    pub version: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct JavaManifest {
    /// Version de Java recommandée (ex. 21).
    pub version: u32,
    /// Version minimale acceptée si Java est déjà installé sur le PC.
    #[serde(default)]
    pub minimum_version: Option<u32>,
}

/// Un mod à installer, avec au moins une empreinte pour vérifier le téléchargement.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModManifest {
    /// Nom du fichier (ex. `sodium-0.6.0.jar`).
    pub name: String,
    pub id: String,
    pub version: String,
    pub loader: String,
    /// Taille en octets.
    pub size: u64,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub sha512: Option<String>,
    pub url: String,
}

/// Dernier manifest chargé, gardé en mémoire pour les autres commandes (paramètres, lancement).
pub struct ManifestState(pub Mutex<Option<LauncherManifest>>);

/// Vérifie qu'une empreinte a la bonne longueur et ne contient que des caractères hexadécimaux.
fn validate_hash(hash: &str, expected_length: usize, label: &str) -> Result<(), String> {
    if hash.len() != expected_length || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!("Hash {label} invalide dans le manifest."));
    }
    Ok(())
}

/// Contrôle complet du manifest avant de s'en servir. Le manifest vient d'internet :
/// on refuse tout ce qui est incomplet ou potentiellement dangereux (noms de fichiers piégés, etc.).
pub fn validate_manifest(manifest: &LauncherManifest) -> Result<(), String> {
    if manifest.version.trim().is_empty() || manifest.modpack.name.trim().is_empty() {
        return Err("Le manifest est incomplet : version et nom du modpack sont requis.".into());
    }

    // Ancien format (pas de liste de serveurs) : le modpack doit tout définir lui-même.
    if manifest.modpack.servers.is_empty() {
        validate_runtime_config(
            manifest.modpack.minecraft.as_ref(),
            manifest.modpack.loader.as_ref(),
            manifest.modpack.java.as_ref(),
        )?;
    }
    // Chaque serveur : identifiant valide et unique (insensible à la casse), configuration complète.
    let mut server_ids = std::collections::HashSet::new();
    for server in &manifest.modpack.servers {
        if server.id.trim().is_empty()
            || server.id.len() > 64
            || !server.id.chars().all(|character| {
                character.is_ascii_alphanumeric() || character == '-' || character == '_'
            })
            || !server_ids.insert(server.id.to_ascii_lowercase())
        {
            return Err("Chaque serveur doit avoir un identifiant unique composé de lettres, chiffres, _ ou -.".into());
        }
        validate_runtime_config(
            server
                .minecraft
                .as_ref()
                .or(manifest.modpack.minecraft.as_ref()),
            server.loader.as_ref().or(manifest.modpack.loader.as_ref()),
            server.java.as_ref().or(manifest.modpack.java.as_ref()),
        )?;
    }

    // Adresses et ports (liste de serveurs + serveur unique de l'ancien format).
    for server in manifest
        .modpack
        .servers
        .iter()
        .chain(manifest.modpack.server.iter())
    {
        if let Some(address) = server.address.as_deref().or(server.ip.as_deref()) {
            if address.trim().is_empty() || address.bytes().any(|byte| byte.is_ascii_whitespace()) {
                return Err("L’adresse du serveur Minecraft dans le manifest est invalide.".into());
            }
        }
        if server.port == Some(0) {
            return Err("Le port Minecraft indiqué dans le manifest est invalide.".into());
        }
    }

    // Les mods à tous les niveaux.
    validate_mods(&manifest.mods)?;
    validate_mods(&manifest.modpack.mods)?;
    for server in &manifest.modpack.servers {
        validate_mods(&server.mods)?;
    }
    Ok(())
}

/// Vérifie que Minecraft, le loader et Java sont tous définis et cohérents.
fn validate_runtime_config(
    minecraft: Option<&MinecraftManifest>,
    loader: Option<&LoaderManifest>,
    java: Option<&JavaManifest>,
) -> Result<(), String> {
    if minecraft.is_none() || loader.is_none() || java.is_none() {
        return Err(
            "Chaque serveur doit définir Minecraft, loader et Java (ou les hériter du modpack)."
                .into(),
        );
    }
    if minecraft.is_some_and(|minecraft| minecraft.version.as_string().trim().is_empty())
        || loader.is_some_and(|loader| loader.loader_type.trim().is_empty())
    {
        return Err("La configuration Minecraft ou loader du serveur est invalide.".into());
    }
    // Java : version non nulle, et version minimale entre 1 et la version recommandée.
    if let Some(java) = java {
        if java.version == 0
            || java
                .minimum_version
                .is_some_and(|minimum| minimum == 0 || minimum > java.version)
        {
            return Err("La version Java du serveur est invalide.".into());
        }
    }
    Ok(())
}

/// Vérifie une liste de mods : nom de fichier simple en .jar et unique, taille plausible,
/// au moins une empreinte bien formée, URL en http(s).
fn validate_mods(mods: &[ModManifest]) -> Result<(), String> {
    let mut names = std::collections::HashSet::new();
    for item in mods {
        // Le nom doit être un nom de fichier seul : « ../outside.jar » serait refusé
        // car son `file_name()` (« outside.jar ») diffère du nom complet.
        let filename = Path::new(&item.name)
            .file_name()
            .and_then(|value| value.to_str());
        if filename != Some(item.name.as_str())
            || item.name.trim().is_empty()
            || !item.name.to_ascii_lowercase().ends_with(".jar")
            || !names.insert(item.name.to_ascii_lowercase())
        {
            return Err(format!(
                "Nom de mod invalide ou dupliqué dans le manifest : {}",
                item.name
            ));
        }
        // Entre 1 octet et 1 Go.
        if item.size == 0 || item.size > 1_073_741_824 {
            return Err(format!("Taille invalide pour le mod {}.", item.name));
        }
        if item.sha1.is_none() && item.sha256.is_none() && item.sha512.is_none() {
            return Err(format!(
                "Aucun hash de vérification fourni pour le mod {}.",
                item.name
            ));
        }
        // Longueurs en hexadécimal : SHA-1 = 40, SHA-256 = 64, SHA-512 = 128 caractères.
        if let Some(hash) = &item.sha1 {
            validate_hash(hash, 40, &format!("SHA-1 de {}", item.name))?;
        }
        if let Some(hash) = &item.sha256 {
            validate_hash(hash, 64, &format!("SHA-256 de {}", item.name))?;
        }
        if let Some(hash) = &item.sha512 {
            validate_hash(hash, 128, &format!("SHA-512 de {}", item.name))?;
        }
        let url = reqwest::Url::parse(&item.url)
            .map_err(|error| format!("URL invalide pour le mod {} : {error}", item.name))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!("Protocole non autorisé pour le mod {}.", item.name));
        }
    }
    Ok(())
}

/// Télécharge et valide le manifest, puis le met en cache sur disque.
/// En cas d'échec (hors ligne, serveur en panne…), utilise la dernière copie en cache.
pub async fn fetch_manifest(paths: &AppPaths) -> Result<LauncherManifest, String> {
    let url =
        std::env::var("HERETIC_MANIFEST_URL").unwrap_or_else(|_| DEFAULT_MANIFEST_URL.to_owned());
    let client = reqwest::Client::builder()
        .user_agent("Heretic Launcher")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())?;
    let cache_path = paths.manifest_cache.clone();

    // Bloc asynchrone exécuté immédiatement : permet d'utiliser `?` et de récupérer
    // un seul `Result` pour toute la partie « en ligne ».
    let remote_result = async {
        let manifest = client
            .get(&url)
            .send()
            .await
            .map_err(|error| format!("Impossible de récupérer le manifest : {error}"))?
            .error_for_status()
            .map_err(|error| format!("Le serveur du manifest a répondu une erreur : {error}"))?
            .json::<LauncherManifest>()
            .await
            .map_err(|error| format!("Manifest illisible : {error}"))?;
        validate_manifest(&manifest)?;
        // Manifest valide : on le sauvegarde pour le mode hors ligne.
        json::save(&cache_path, &manifest)
            .map_err(|error| format!("Impossible de mettre le manifest en cache : {error}"))?;
        Ok::<LauncherManifest, String>(manifest)
    }
    .await;

    match remote_result {
        Ok(manifest) => Ok(manifest),
        // Échec en ligne : on tente le cache. Si le cache manque aussi,
        // on renvoie l'erreur d'origine (plus parlante).
        Err(remote_error) => {
            let cached = tokio::fs::read(&cache_path)
                .await
                .map_err(|_| remote_error.clone())?;
            let manifest: LauncherManifest = serde_json::from_slice(&cached)
                .map_err(|error| format!("{remote_error}. Cache du manifest invalide : {error}"))?;
            validate_manifest(&manifest).map_err(|error| format!("{remote_error}. {error}"))?;
            Ok(manifest)
        }
    }
}

/// Crée ou met à jour l'instance locale pour qu'elle corresponde au manifest
/// (version de Minecraft, loader, adresse du serveur), puis la sélectionne.
fn apply_manifest_instance(
    manifest: &LauncherManifest,
    paths: &AppPaths,
    config: &Mutex<Config>,
) -> Result<(), String> {
    let pack = &manifest.modpack;
    // L'id de l'instance est dérivé de l'id du modpack.
    let id = slugify(&pack.id.as_string());
    if id.is_empty() {
        return Err("Le nom du modpack ne peut pas produire un identifiant d’instance.".into());
    }
    let selected_server_id = config
        .lock()
        .map_err(|error| error.to_string())?
        .selected_server_id
        .clone();
    let server = pack.find_server(selected_server_id.as_deref());
    // Ancien format sans liste : pas d'id de serveur à mémoriser.
    let resolved_server_id = if pack.servers.is_empty() {
        None
    } else {
        server.map(|server| server.id.clone())
    };
    // Réglages effectifs du serveur choisi (avec héritage).
    let minecraft_version = pack
        .minecraft_for(server)
        .ok_or("Le manifest ne définit pas de version Minecraft pour ce serveur")?
        .version
        .as_string();
    let loader = pack
        .loader_for(server)
        .ok_or("Le manifest ne définit pas de loader pour ce serveur")?;
    let loader_version = loader.version.clone();
    let server_address = pack.server_address(server);
    // Instance existante, ou nouvelle instance si elle n'existe pas encore.
    let current = Instance::load(&paths.profiles, &id);
    let instance_exists = current.is_ok();
    let mut instance = match current {
        Ok(instance) => instance,
        Err(_) => Instance {
            id: id.clone(),
            name: pack.name.clone(),
            minecraft_version: minecraft_version.clone(),
            loader: loader.loader_type.clone(),
            loader_version: loader_version.clone(),
            server_address: server_address.clone(),
            installed: false,
            manifest_version: Some(manifest.version.clone()),
        },
    };

    // Quelque chose d'important a-t-il changé depuis la dernière installation ?
    let changed = instance.manifest_version.as_deref() != Some(manifest.version.as_str())
        || instance.minecraft_version != minecraft_version
        || instance.loader != loader.loader_type
        || instance.loader_version != loader_version;
    // Met à jour l'instance avec les valeurs du manifest.
    instance.name = pack.name.clone();
    instance.minecraft_version = minecraft_version;
    instance.loader = loader.loader_type.clone();
    instance.loader_version = loader_version;
    instance.server_address = server_address;
    instance.manifest_version = Some(manifest.version.clone());
    // Si oui, l'instance devra être réinstallée au prochain lancement.
    if changed {
        instance.installed = false;
    }

    if instance_exists {
        instance.save(&paths.profiles)?;
    } else {
        Instance::create(&paths.profiles, instance)?;
    }

    // Mémorise le serveur et l'instance sélectionnés (sauvegarde seulement si changement).
    let mut config = config.lock().map_err(|error| error.to_string())?;
    if config.selected_server_id != resolved_server_id {
        config.selected_server_id = resolved_server_id;
        config.save(&paths.config)?;
    }
    if config.selected_instance.as_deref() != Some(&id) {
        config.selected_instance = Some(id);
        config.save(&paths.config)?;
    }
    Ok(())
}

/// Commande appelée par l'interface au démarrage (et au changement de serveur) :
/// récupère le manifest, synchronise l'instance, le met en mémoire et prévient l'interface.
#[tauri::command]
pub async fn get_launcher_manifest(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    state: State<'_, ManifestState>,
) -> Result<LauncherManifest, String> {
    let manifest = fetch_manifest(&paths).await?;
    apply_manifest_instance(&manifest, &paths, &config)?;
    *state.0.lock().map_err(|error| error.to_string())? = Some(manifest.clone());
    // Événement « manifest-updated » : les autres parties de l'interface peuvent se rafraîchir.
    let _ = app.emit("manifest-updated", &manifest);
    Ok(manifest)
}

// Tests unitaires (`cargo test`).
#[cfg(test)]
mod tests {
    use super::{LauncherManifest, validate_manifest};

    /// Exemple de manifest au format « serveur unique » renvoyé par l'API.
    const SAMPLE: &str = r#"{
            "version":"b16c94a604c11c6c53657c6b1028ededcec50fe6",
            "modpack":{
                "id":1,"name":"Heretic","version":"1.0.0","description":"Heretic's modpack",
                "author":"AfterChange","minecraft":{"version":26.2},
                "loader":{"type":"fabric","version":"0.161.0+26.2"},
                "java":{"version":25,"minimum_version":21},
                "server":{"ip":"185.146.193.136","port":38742}
            },
            "count":1,
            "mods":[{
                "name":"fabric-api-0.161.0+26.2.jar","id":"fabric-api","version":"0.161.0+26.2",
                "loader":"fabric","size":3,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d",
                "sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                "url":"http://localhost:81/mods/files/fabric-api.jar"
            }]
        }"#;

    /// L'exemple est lu et validé ; version numérique convertie en texte ; adresse complétée.
    #[test]
    fn parses_and_validates_the_api_manifest_shape() {
        let manifest: LauncherManifest = serde_json::from_str(SAMPLE).unwrap();
        validate_manifest(&manifest).unwrap();
        assert_eq!(
            manifest
                .modpack
                .minecraft
                .as_ref()
                .unwrap()
                .version
                .as_string(),
            "26.2"
        );
        assert_eq!(
            manifest.modpack.java.as_ref().unwrap().minimum_version,
            Some(21)
        );
        assert_eq!(
            manifest
                .modpack
                .server_address(manifest.modpack.server.as_ref())
                .as_deref(),
            Some("185.146.193.136:38742")
        );
        assert_eq!(manifest.mods.len(), 1);
    }

    /// Un nom de mod « ../outside.jar » (au niveau racine) est refusé.
    #[test]
    fn rejects_manifest_mod_path_traversal() {
        let unsafe_manifest = SAMPLE.replace("fabric-api-0.161.0+26.2.jar", "../outside.jar");
        let manifest: LauncherManifest = serde_json::from_str(&unsafe_manifest).unwrap();
        assert!(validate_manifest(&manifest).is_err());
    }

    /// Même chose au niveau du modpack.
    #[test]
    fn rejects_modpack_level_mod_path_traversal() {
        let json = SAMPLE.replace(
            "\"java\":{\"version\":25,\"minimum_version\":21},",
            "\"java\":{\"version\":25,\"minimum_version\":21},\"mods\":[{\"name\":\"../outside.jar\",\"id\":\"bad\",\"version\":\"1\",\"loader\":\"fabric\",\"size\":3,\"sha1\":\"a9993e364706816aba3e25717850c26c9cd0d89d\",\"url\":\"http://localhost/bad.jar\"}],",
        );
        let manifest: LauncherManifest = serde_json::from_str(&json).unwrap();
        assert!(validate_manifest(&manifest).is_err());
    }

    /// Format multi-serveur : réglages par serveur, news, serveur inconnu → premier serveur.
    #[test]
    fn parses_multi_server_manifest_with_per_server_game_settings() {
        let json = r#"{
            "version":"hash",
            "modpack":{"id":"heretic","name":"Heretic","version":"1.0.0","servers":[
                {"id":"main","name":"Principal","address":"play.example.net","port":25565,
                 "minecraft":{"version":"26.2"},"loader":{"type":"fabric","version":"0.20.1"},
                 "java":{"version":25,"minimum_version":21},
                 "news":[{"id":"2026-11-23-test","title":"Test","date":"2026-11-23","body":"Ceci est une news de test"}],"mods":[]},
                {"id":"latest","name":"Latest","address":null,"port":null,
                 "minecraft":{"version":"26.3"},"loader":{"type":"vanilla","version":null},
                 "java":{"version":25,"minimum_version":21},"mods":[]}
            ]}
        }"#;
        let manifest: LauncherManifest = serde_json::from_str(json).unwrap();
        validate_manifest(&manifest).unwrap();

        let latest = manifest.modpack.find_server(Some("latest")).unwrap();
        let main = manifest.modpack.find_server(Some("main")).unwrap();
        assert_eq!(main.news[0]["title"], "Test");
        assert_eq!(main.news[0]["body"], "Ceci est une news de test");
        assert_eq!(
            manifest
                .modpack
                .minecraft_for(Some(latest))
                .unwrap()
                .version
                .as_string(),
            "26.3"
        );
        assert_eq!(
            manifest
                .modpack
                .loader_for(Some(latest))
                .unwrap()
                .loader_type,
            "vanilla"
        );
        assert_eq!(manifest.modpack.server_address(Some(latest)), None);
        assert_eq!(
            manifest.modpack.find_server(Some("unknown")).unwrap().id,
            "main"
        );
    }
}
