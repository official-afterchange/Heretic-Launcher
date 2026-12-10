// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Java lancé sans fenêtre de console sous Windows via Claude Code le 10/12/2026.
// ============================================================================

// Lancement de Minecraft : c'est le fichier qui orchestre tout quand le joueur clique « Jouer ».
//
// Déroulé de `launch_instance` → `run` :
//   1. vérifier la session du compte Heretic (rafraîchir le jeton si besoin) ;
//   2. lire dans le manifest la configuration du serveur choisi ;
//   3. migrer les anciennes données de jeu si nécessaire ;
//   4. installer Minecraft (`prepare`) puis synchroniser les mods du modpack ;
//   5. trouver ou installer Java ;
//   6. préparer authlib-injector (redirection de l'authentification vers Heretic IDP) ;
//   7. construire la ligne de commande Java et démarrer le jeu ;
//   8. enregistrer la sortie du jeu dans des fichiers de logs et prévenir l'interface à la fermeture.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use tauri::{AppHandle, Emitter, State};
// `Command` asynchrone : lance un programme externe (ici Java) sans bloquer le launcher.
use tokio::process::Command;

use crate::{
    auth::{AuthState, authlib_injector, http_client, session_for_launch, yggdrasil},
    launcher::{
        download::{download_file, write_atomic},
        manifest::{LauncherManifest, ManifestState},
        prepare::{Prepared, emit, extract_archive, prepare, rules_allow},
        version::{ArgumentValue, ConditionalArgument, VersionArgument},
    },
    storage::{config::Config, instance::Instance, paths::AppPaths},
};

/// Empêche plusieurs préparations/lancements simultanés.
/// `true` = une opération est en cours. Partagé (Arc) avec la tâche qui surveille le jeu,
/// qui le remet à `false` quand Minecraft se ferme.
pub struct LaunchState(pub Arc<AtomicBool>);

/// Identité du joueur authentifié via Heretic-IDP.
struct LaunchIdentity {
    /// Pseudo affiché en jeu.
    name: String,
    /// UUID du profil.
    uuid: String,
    /// Jeton d'accès transmis au jeu pour rejoindre les serveurs.
    access_token: String,
}

/// Transforme la valeur d'un argument (texte unique ou liste) en liste de textes.
fn arguments_from_value(value: &ArgumentValue) -> Vec<String> {
    match value {
        ArgumentValue::One(value) => vec![value.clone()],
        ArgumentValue::Many(values) => values.clone(),
    }
}

/// Aplatit la liste d'arguments du JSON de version en ne gardant que ceux
/// dont les règles s'appliquent à cette machine.
fn collect_arguments(arguments: &[VersionArgument]) -> Vec<String> {
    let mut result = Vec::new();
    for argument in arguments {
        match argument {
            VersionArgument::Plain(value) => result.push(value.clone()),
            VersionArgument::Conditional(ConditionalArgument { rules, value }) => {
                if rules.is_empty() || rules_allow(Some(rules)) {
                    result.extend(arguments_from_value(value));
                }
            }
        }
    }
    result
}

/// Table des variables `${...}` utilisées dans les arguments Mojang et leur valeur réelle.
/// Ex. `--username ${auth_player_name}` deviendra `--username MonPseudo`.
fn substitutions(
    prepared: &Prepared,
    identity: &LaunchIdentity,
    libraries_dir: &std::path::Path,
) -> HashMap<String, String> {
    // Le classpath (liste des jars) se sépare par « ; » sous Windows et « : » ailleurs.
    let classpath_separator = if cfg!(windows) { ";" } else { ":" };
    // Classpath = toutes les librairies + le jar client à la fin.
    let mut classpath = prepared.libraries.clone();
    classpath.push(prepared.client_jar.clone());
    let classpath = classpath
        .iter()
        .map(|path| path.to_string_lossy())
        .collect::<Vec<_>>()
        .join(classpath_separator);
    let mut values = HashMap::new();
    // --- Variables JVM ---
    values.insert(
        "${natives_directory}".into(),
        prepared.natives_dir.to_string_lossy().into_owned(),
    );
    values.insert("${launcher_name}".into(), "Heretic Launcher".into());
    values.insert(
        "${launcher_version}".into(),
        env!("CARGO_PKG_VERSION").into(),
    );
    values.insert("${classpath}".into(), classpath);
    values.insert("${classpath_separator}".into(), classpath_separator.into());
    values.insert(
        "${library_directory}".into(),
        libraries_dir.to_string_lossy().into_owned(),
    );
    // --- Variables du jeu ---
    values.insert("${version_name}".into(), prepared.meta.id.clone());
    values.insert("${version_type}".into(), "release".into());
    // Identité du joueur.
    values.insert("${auth_player_name}".into(), identity.name.clone());
    values.insert("${auth_uuid}".into(), identity.uuid.clone());
    values.insert("${auth_access_token}".into(), identity.access_token.clone());
    // Ancien format de session (très vieilles versions).
    values.insert(
        "${auth_session}".into(),
        format!("token:{}:{}", identity.access_token, identity.uuid),
    );
    // « mojang » = compte Yggdrasil classique (par opposition à « msa » = compte Microsoft).
    values.insert("${user_type}".into(), "mojang".into());
    values.insert("${user_properties}".into(), "{}".into());
    // Champs propres aux comptes Microsoft/Xbox : laissés vides.
    values.insert("${auth_xuid}".into(), String::new());
    values.insert("${clientid}".into(), String::new());
    values.insert(
        "${game_directory}".into(),
        prepared.game_dir.to_string_lossy().into_owned(),
    );
    values.insert(
        "${assets_root}".into(),
        prepared.assets_dir.to_string_lossy().into_owned(),
    );
    values.insert(
        "${assets_index_name}".into(),
        prepared.meta.asset_index.id.clone(),
    );
    // Taille de fenêtre par défaut (utilisée seulement si l'option est activée).
    values.insert("${resolution_width}".into(), "854".into());
    values.insert("${resolution_height}".into(), "480".into());
    values
}

/// Remplace toutes les variables `${...}` présentes dans `value` par leur valeur.
fn expand(value: &str, values: &HashMap<String, String>) -> String {
    // `fold` applique successivement chaque remplacement sur le texte.
    values
        .iter()
        .fold(value.to_owned(), |expanded, (key, replacement)| {
            expanded.replace(key, replacement)
        })
}
/// Découpe l'adresse du serveur (issue du manifest) en (hôte, port).
/// Variante plus permissive que celle de `minecraft.rs` : un port illisible est ignoré
/// et remplacé par 25565 au lieu de provoquer une erreur.
fn parse_server_address(address: &str) -> Result<(String, u16), String> {
    let address = address.trim();
    let (host, port) = if let Some(bracketed) = address.strip_prefix('[') {
        // IPv6 entre crochets : « [hôte]:port » ou « [hôte] ».
        let (host, suffix) = bracketed
            .split_once(']')
            .ok_or_else(|| "Adresse serveur IPv6 invalide dans le manifest.".to_string())?;
        if host.is_empty() {
            return Err("Adresse serveur invalide dans le manifest.".into());
        }
        match suffix.strip_prefix(':') {
            Some(port) => (
                host.to_owned(),
                port.parse::<u16>()
                    .map_err(|_| "Port serveur invalide dans le manifest")?,
            ),
            None if suffix.is_empty() => (host.to_owned(), 25565),
            None => return Err("Adresse serveur IPv6 invalide dans le manifest.".into()),
        }
    } else if let Some((host, port)) = address.rsplit_once(':') {
        // Au moins un « : » : si ce qui suit est un port valide, on le prend ;
        // sinon (ex. IPv6 sans crochets), l'adresse entière est l'hôte.
        match port.parse::<u16>() {
            Ok(port) if !host.is_empty() => (host.to_owned(), port),
            _ if !address.is_empty() => (address.to_owned(), 25565),
            _ => return Err("Adresse serveur vide dans le manifest.".into()),
        }
    } else if !address.is_empty() {
        // Pas de port : 25565 par défaut.
        (address.to_owned(), 25565)
    } else {
        return Err("Adresse serveur vide dans le manifest.".into());
    };

    if port == 0 || host.bytes().any(|byte| byte.is_ascii_whitespace()) {
        return Err("Adresse serveur invalide dans le manifest.".into());
    }
    Ok((host, port))
}

/// Ajoute l'option `--quickPlayMultiplayer <adresse>` : le jeu se connecte
/// directement au serveur dès son démarrage (fonctionnalité de Minecraft 1.20+).
fn append_quick_play_server(game_args: &mut Vec<String>, address: &str) -> Result<(), String> {
    let (host, port) = parse_server_address(address)?;
    // Une IPv6 (contient « : ») doit être remise entre crochets.
    let address = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    // Retire une éventuelle option déjà présente avant d'ajouter la nôtre.
    // (Seul le drapeau est retiré, pas sa valeur : cas qui ne se produit pas en pratique.)
    game_args.retain(|argument| argument != "--quickPlayMultiplayer");
    game_args.extend(["--quickPlayMultiplayer".into(), address]);
    Ok(())
}

/// Construit la liste complète des arguments passés à `java` :
/// [arguments JVM] [classe principale] [arguments du jeu]
fn build_game_arguments(
    prepared: &Prepared,
    identity: &LaunchIdentity,
    agent_args: Vec<String>,
    ram_mb: u32,
    libraries_dir: &std::path::Path,
    server_address: Option<&str>,
) -> Result<Vec<String>, String> {
    let values = substitutions(prepared, identity, libraries_dir);
    // authlib-injector doit être chargé avant les arguments JVM de la version.
    let mut jvm = agent_args;
    jvm.extend(
        collect_arguments(&prepared.meta.arguments.jvm)
            .iter()
            .map(|arg| expand(arg, &values)),
    );
    // Arguments du jeu : ancien format (une chaîne à découper sur les espaces) ou nouveau format.
    let game_args = if let Some(legacy) = &prepared.meta.minecraft_arguments {
        legacy
            .split_whitespace()
            .map(|arg| expand(arg, &values))
            .collect::<Vec<_>>()
    } else {
        collect_arguments(&prepared.meta.arguments.game)
            .iter()
            .map(|arg| expand(arg, &values))
            .collect::<Vec<_>>()
    };
    let mut game_args = game_args;
    // Connexion automatique au serveur si une adresse est connue.
    if let Some(address) = server_address {
        append_quick_play_server(&mut game_args, address)?;
    }

    // Les anciennes versions ne fournissent pas tous les arguments JVM : on complète ce qui manque.
    let classpath = values.get("${classpath}").cloned().unwrap_or_default();
    // Classpath : où Java doit chercher les classes.
    if !jvm.iter().any(|arg| arg == "-cp" || arg == "-classpath") {
        jvm.push("-cp".into());
        jvm.push(classpath);
    }
    // Mémoire maximale : valeur de la config, avec un minimum de 1 Go.
    if !jvm.iter().any(|arg| arg.starts_with("-Xmx")) {
        jvm.push(format!("-Xmx{}M", ram_mb.max(1024)));
    }
    // Dossier des bibliothèques natives (.dll).
    if !jvm
        .iter()
        .any(|arg| arg.starts_with("-Djava.library.path="))
    {
        jvm.push(format!(
            "-Djava.library.path={}",
            prepared.natives_dir.display()
        ));
    }
    // Classe principale, puis arguments du jeu.
    jvm.push(prepared.meta.main_class.clone());
    jvm.extend(game_args);
    Ok(jvm)
}

/// Extrait le numéro de version majeure depuis la sortie de `java -version`.
/// Ex. `openjdk version "21.0.6"` → 21 ; ancien format `java version "1.8.0_452"` → 8.
fn parse_java_major(output: &[u8]) -> Option<u32> {
    let output = String::from_utf8_lossy(output);
    // La version est le texte entre les premiers guillemets.
    let quote = output.find('"')?;
    let version = &output[quote + 1..];
    let first = version.split(['.', '"', '-']).next()?.parse::<u32>().ok()?;
    if first == 1 {
        // Ancien format « 1.X » : la vraie version est le deuxième nombre.
        version.split('.').nth(1)?.parse().ok()
    } else {
        Some(first)
    }
}

// Tests unitaires (`cargo test`) : version de Java, adresses, option quickPlay.
#[cfg(test)]
mod java_tests {
    use super::{append_quick_play_server, parse_java_major, parse_server_address};

    #[test]
    fn parses_modern_java_version_output() {
        assert_eq!(
            parse_java_major(b"openjdk version \"21.0.6\" 2025-01-21"),
            Some(21)
        );
    }

    #[test]
    fn parses_legacy_java_version_output() {
        assert_eq!(parse_java_major(b"java version \"1.8.0_452\""), Some(8));
    }

    #[test]
    fn parses_server_host_and_manifest_port() {
        assert_eq!(
            parse_server_address("185.146.193.136:38742").unwrap(),
            ("185.146.193.136".into(), 38742)
        );
    }

    #[test]
    fn parses_bracketed_ipv6_server_address() {
        assert_eq!(
            parse_server_address("[2001:db8::1]:25565").unwrap(),
            ("2001:db8::1".into(), 25565)
        );
    }

    #[test]
    fn rejects_invalid_server_port() {
        assert!(parse_server_address("server.example:0").is_err());
    }

    #[test]
    fn generates_minecraft_quick_play_argument() {
        let mut args = vec!["--username".into(), "Player".into()];
        append_quick_play_server(&mut args, "185.146.193.136:38742").unwrap();
        assert_eq!(
            args,
            vec![
                "--username",
                "Player",
                "--quickPlayMultiplayer",
                "185.146.193.136:38742"
            ]
        );
    }

    #[test]
    fn generates_quick_play_argument_for_ipv6() {
        let mut args = Vec::new();
        append_quick_play_server(&mut args, "[2001:db8::1]:25565").unwrap();
        assert_eq!(args, vec!["--quickPlayMultiplayer", "[2001:db8::1]:25565"]);
    }
}

// --- Réponse de l'API Adoptium (téléchargement de Java « Temurin ») ---
// On ne lit que : [ { "binary": { "package": { "link": "...", "checksum": "..." } } } ]

#[derive(Deserialize)]
struct RuntimeAsset {
    binary: RuntimeBinary,
}

#[derive(Deserialize)]
struct RuntimeBinary {
    package: RuntimePackage,
}

#[derive(Deserialize)]
struct RuntimePackage {
    /// URL de l'archive ZIP.
    link: String,
    /// SHA-256 attendu de l'archive.
    checksum: String,
}

/// Cherche récursivement `bin/java.exe` sous `root` (l'archive contient un sous-dossier
/// dont le nom varie selon la version, ex. `jdk-21.0.6+7-jre/`).
fn find_java(root: &Path) -> Option<PathBuf> {
    let direct = root.join("bin").join("java.exe");
    if direct.is_file() {
        return Some(direct);
    }
    let entries = fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        if entry.file_type().ok()?.is_dir() {
            if let Some(java) = find_java(&entry.path()) {
                return Some(java);
            }
        }
    }
    None
}

/// Prépare une commande qui lance Java SANS fenêtre de console sous Windows.
///
/// Le launcher utilise `java.exe` (et non `javaw.exe`) pour pouvoir lire la sortie du jeu et l'écrire
/// dans les logs. Mais `java.exe` est un programme « console » : lancé depuis le launcher, qui n'a pas
/// de console, Windows lui en ouvre une nouvelle. Cette fenêtre restait ouverte pendant toute la partie,
/// et la fermer tuait le jeu. `CREATE_NO_WINDOW` demande à Windows de ne pas créer cette fenêtre ;
/// la sortie du jeu reste lisible, car elle passe par des tubes (`Stdio::piped`), pas par la console.
/// Sur macOS et Linux, rien ne change.
fn java_command(java_path: &str) -> Command {
    let mut command = Command::new(java_path);
    #[cfg(windows)]
    {
        /// Drapeau de création de processus Windows : pas de fenêtre de console.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Exécute `<java_path> -version` et renvoie la version majeure, ou `None` si Java est introuvable.
async fn java_major(java_path: &str) -> Option<u32> {
    let output = java_command(java_path)
        .arg("-version")
        .output()
        .await
        .ok()?;
    if !output.status.success() {
        return None;
    }
    // `java -version` écrit sur stderr (selon les versions) : on regarde les deux sorties.
    parse_java_major(&[output.stdout.as_slice(), output.stderr.as_slice()].concat())
}

/// Si l'utilisateur a configuré `javaw.exe` (version sans console), on préfère `java.exe`
/// du même dossier : `javaw` n'affiche pas `-version` et ne permet pas de capturer les logs.
fn usable_java_path(configured: &str) -> String {
    let path = Path::new(configured);
    if path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("javaw.exe"))
    {
        if let Some(parent) = path.parent() {
            let console_java = parent.join("java.exe");
            if console_java.is_file() {
                return console_java.to_string_lossy().into_owned();
            }
        }
    }
    configured.to_owned()
}

/// Renvoie le chemin d'un Java utilisable (version ≥ `minimum_major`), par ordre de priorité :
///   1. le chemin configuré dans les Paramètres (erreur s'il ne convient pas) ;
///   2. le `java` du système (PATH) ;
///   3. un Java déjà téléchargé par le launcher ;
///   4. sinon, téléchargement de Java `target_major` depuis Adoptium (Windows x64 uniquement).
async fn ensure_java(
    app: &AppHandle,
    paths: &AppPaths,
    configured_path: Option<&str>,
    target_major: u32,
    minimum_major: u32,
) -> Result<String, String> {
    // 1) Chemin configuré (« java » seul est traité comme « non configuré »).
    if let Some(configured) = configured_path
        .map(str::trim)
        .filter(|path| !path.is_empty() && *path != "java")
    {
        let configured = usable_java_path(configured);
        let major = java_major(&configured).await.ok_or_else(|| {
            format!("Java introuvable avec le chemin configuré « {configured} ».")
        })?;
        if major < minimum_major {
            return Err(format!(
                "Java {minimum_major} minimum est requis, mais le chemin configuré utilise Java {major}."
            ));
        }
        return Ok(configured);
    }

    // 2) Java du système.
    if java_major("java")
        .await
        .is_some_and(|major| major >= minimum_major)
    {
        return Ok("java".into());
    }

    // 3) Java déjà installé par le launcher dans `runtimes/java/temurin-<version>`.
    let install_dir = paths.java.join(format!("temurin-{target_major}"));
    if let Some(java) = find_java(&install_dir) {
        if java_major(&java.to_string_lossy())
            .await
            .is_some_and(|major| major >= minimum_major)
        {
            // Nettoie une éventuelle archive restée d'une installation précédente.
            let _ = tokio::fs::remove_file(paths.java.join(format!("temurin-{target_major}.zip")))
                .await;
            return Ok(java.to_string_lossy().into_owned());
        }
    }

    // 4) Téléchargement automatique : seulement géré pour Windows 64 bits.
    if !cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        return Err(format!(
            "Aucun Java {minimum_major} compatible trouvé. Configure son chemin dans Paramètres."
        ));
    }

    emit(
        app,
        "java",
        format!("Téléchargement de Java {target_major}…"),
    );
    // Délai généreux (10 min) : l'archive fait plusieurs dizaines de Mo.
    let client = reqwest::Client::builder()
        .user_agent("Heretic Launcher")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|error| error.to_string())?;
    // Demande à Adoptium la dernière version « GA » (stable) d'un JRE Windows x64.
    let api = format!(
        "https://api.adoptium.net/v3/assets/feature_releases/{target_major}/ga?architecture=x64&image_type=jre&os=windows&page=0&page_size=1&project=jdk&sort_method=DEFAULT&sort_order=DESC&vendor=eclipse"
    );
    let assets: Vec<RuntimeAsset> = client
        .get(api)
        .send()
        .await
        .map_err(|error| format!("Impossible de récupérer Java {target_major} : {error}"))?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json()
        .await
        .map_err(|error| format!("Réponse invalide du service Java : {error}"))?;
    let package = assets
        .into_iter()
        .next()
        .ok_or_else(|| format!("Aucun runtime Java {target_major} disponible pour Windows x64."))?
        .binary
        .package;
    let archive_path = paths.java.join(format!("temurin-{target_major}.zip"));
    // Téléchargement + vérification SHA-256, avec un second essai en cas d'échec.
    let mut verified_archive = false;
    for attempt in 0..2 {
        if attempt > 0 {
            let _ = tokio::fs::remove_file(&archive_path).await;
        }
        // `None` : pas de SHA-1 ici, on vérifie le SHA-256 juste après.
        download_file(&client, &package.link, &archive_path, None).await?;
        let archive_bytes = tokio::fs::read(&archive_path)
            .await
            .map_err(|error| error.to_string())?;
        let actual_checksum = hex::encode(Sha256::digest(&archive_bytes));
        if actual_checksum.eq_ignore_ascii_case(&package.checksum) {
            verified_archive = true;
            break;
        }
        let _ = tokio::fs::remove_file(&archive_path).await;
    }
    if !verified_archive {
        return Err(
            "La vérification SHA-256 de l’archive Java a échoué après un nouveau téléchargement."
                .into(),
        );
    }

    // Extraction dans un dossier temporaire « .staging » : l'installation finale
    // ne remplace l'ancienne que si tout s'est bien passé.
    let extraction_dir = paths.java.join(format!("temurin-{target_major}.staging"));
    let _ = tokio::fs::remove_dir_all(&extraction_dir).await;
    let archive_to_extract = archive_path.clone();
    let extraction_target = extraction_dir.clone();
    // L'extraction est une opération bloquante (lecture ZIP synchrone) :
    // on l'exécute sur un thread dédié pour ne pas figer les autres tâches.
    tokio::task::spawn_blocking(move || {
        extract_archive(&archive_to_extract, &extraction_target, &[])
    })
    .await
    // Double `?` : le premier pour l'échec du thread, le second pour l'erreur d'extraction.
    .map_err(|error| format!("Erreur lors de l’installation de Java : {error}"))??;

    // Vérifie que le Java extrait fonctionne et a la bonne version.
    let staged_java = find_java(&extraction_dir).ok_or_else(|| {
        format!(
            "Java {target_major} a été téléchargé, mais java.exe est introuvable dans l’archive."
        )
    })?;
    let staged_java_path = staged_java.to_string_lossy().into_owned();
    let staged_major = java_major(&staged_java_path)
        .await
        .ok_or_else(|| "Le runtime Java téléchargé ne peut pas être exécuté.".to_string())?;
    if staged_major < minimum_major {
        let _ = tokio::fs::remove_dir_all(&extraction_dir).await;
        return Err(format!(
            "Adoptium a fourni Java {staged_major}, alors que Java {minimum_major} minimum est requis."
        ));
    }

    // Remplace l'ancienne installation par la nouvelle.
    if install_dir.exists() {
        tokio::fs::remove_dir_all(&install_dir)
            .await
            .map_err(|error| error.to_string())?;
    }
    tokio::fs::rename(&extraction_dir, &install_dir)
        .await
        .map_err(|error| error.to_string())?;
    let java = find_java(&install_dir)
        .ok_or_else(|| format!("Java {target_major} installé, mais java.exe est introuvable."))?;
    // L'archive ZIP n'est plus utile.
    let _ = tokio::fs::remove_file(&archive_path).await;
    emit(app, "java", format!("Java {target_major} installé."));
    Ok(java.to_string_lossy().into_owned())
}

/// `true` si le fichier existe déjà avec la taille et TOUTES les empreintes indiquées dans le manifest.
async fn file_matches_manifest(path: &Path, item: &crate::launcher::manifest::ModManifest) -> bool {
    let Ok(bytes) = tokio::fs::read(path).await else {
        return false;
    };
    if bytes.len() as u64 != item.size {
        return false;
    }
    // Pour chaque empreinte fournie : si elle ne correspond pas → fichier à retélécharger.
    if item
        .sha1
        .as_ref()
        .is_some_and(|expected| !hex::encode(Sha1::digest(&bytes)).eq_ignore_ascii_case(expected))
    {
        return false;
    }
    if item
        .sha256
        .as_ref()
        .is_some_and(|expected| !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected))
    {
        return false;
    }
    if item
        .sha512
        .as_ref()
        .is_some_and(|expected| !hex::encode(Sha512::digest(&bytes)).eq_ignore_ascii_case(expected))
    {
        return false;
    }
    true
}

/// Met le dossier `mods/` en conformité avec le manifest :
/// - télécharge les mods manquants ou modifiés (avec vérification taille + empreintes) ;
/// - supprime les mods qui faisaient partie du modpack mais n'y sont plus ;
/// - ne touche jamais aux mods ajoutés à la main par le joueur.
async fn sync_manifest_mods(
    app: &AppHandle,
    mods: &[crate::launcher::manifest::ModManifest],
    loader_type: &str,
    game_dir: &Path,
) -> Result<(), String> {
    let mods_dir = game_dir.join("mods");
    tokio::fs::create_dir_all(&mods_dir)
        .await
        .map_err(|error| error.to_string())?;
    let client = reqwest::Client::builder()
        .user_agent("Heretic Launcher")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|error| error.to_string())?;
    // Fichier qui mémorise la liste des mods installés par le modpack lors de la dernière synchro.
    // C'est grâce à lui qu'on sait quels mods on a le droit de supprimer.
    let managed_list = mods_dir.join(".heretic-managed-mods.json");
    let previous: Vec<String> = match tokio::fs::read(&managed_list).await {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    // Noms des mods actuellement demandés par le manifest.
    let names = mods
        .iter()
        .map(|item| item.name.clone())
        .collect::<Vec<_>>();

    for (index, item) in mods.iter().enumerate() {
        // Un mod Fabric dans un modpack vanilla (par exemple) ne fonctionnerait pas.
        if !item.loader.eq_ignore_ascii_case(loader_type) {
            return Err(format!(
                "Le mod {} est prévu pour le loader {}, mais le modpack utilise {}.",
                item.name, item.loader, loader_type
            ));
        }
        let destination = mods_dir.join(&item.name);
        // Déjà à jour : on passe au suivant.
        if file_matches_manifest(&destination, item).await {
            continue;
        }

        emit(
            app,
            "mods",
            format!(
                "Téléchargement des mods du modpack ({}/{}) : {}…",
                index + 1,
                mods.len(),
                item.name
            ),
        );
        let response = client
            .get(&item.url)
            .send()
            .await
            .map_err(|error| format!("Impossible de télécharger {} : {error}", item.name))?
            .error_for_status()
            .map_err(|error| format!("Échec du téléchargement de {} : {error}", item.name))?;
        let bytes = response
            .bytes()
            .await
            .map_err(|error| format!("Téléchargement incomplet de {} : {error}", item.name))?;
        if bytes.len() as u64 != item.size {
            return Err(format!(
                "Taille incorrecte pour {} : attendu {} octets, reçu {}.",
                item.name,
                item.size,
                bytes.len()
            ));
        }
        // Toutes les empreintes fournies doivent correspondre.
        if item.sha1.as_ref().is_some_and(|expected| {
            !hex::encode(Sha1::digest(&bytes)).eq_ignore_ascii_case(expected)
        }) || item.sha256.as_ref().is_some_and(|expected| {
            !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(expected)
        }) || item.sha512.as_ref().is_some_and(|expected| {
            !hex::encode(Sha512::digest(&bytes)).eq_ignore_ascii_case(expected)
        }) {
            return Err(format!(
                "La vérification cryptographique du mod {} a échoué.",
                item.name
            ));
        }

        write_atomic(&destination, &bytes).await?;
    }
    // Supprime les mods qui étaient gérés avant mais ne sont plus dans le manifest.
    for old_name in previous.into_iter().filter(|name| !names.contains(name)) {
        let old_path = mods_dir.join(old_name);
        // Sécurité : on ne supprime que des fichiers situés directement dans `mods/`
        // (protège contre un nom piégé du type « ../fichier » dans la liste).
        if old_path.parent() == Some(mods_dir.as_path()) {
            let _ = tokio::fs::remove_file(old_path).await;
        }
    }
    // Mémorise la nouvelle liste pour la prochaine synchronisation.
    let managed_json = serde_json::to_vec(&names).map_err(|error| error.to_string())?;
    write_atomic(&managed_list, &managed_json).await?;
    emit(
        app,
        "mods",
        format!("{} mods du manifest prêts.", mods.len()),
    );
    Ok(())
}

/// Informations sur le Java trouvé, renvoyées à la page Paramètres.
#[derive(Serialize)]
pub struct JavaRuntimeInfo {
    path: String,
    major: u32,
    required_major: u32,
}

/// Bouton « Détecter / installer Java » de la page Paramètres.
#[tauri::command]
pub async fn detect_or_install_java(
    app: AppHandle,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    launching: State<'_, LaunchState>,
    manifest_state: State<'_, ManifestState>,
) -> Result<JavaRuntimeInfo, String> {
    // `swap(true)` met le drapeau à true ET renvoie l'ancienne valeur, en une seule opération :
    // si elle valait déjà true, une autre opération est en cours.
    if launching.0.swap(true, Ordering::SeqCst) {
        return Err("Une détection ou un lancement est déjà en cours".into());
    }

    // Tout le travail est dans un bloc async pour pouvoir remettre le drapeau à false
    // ensuite, quel que soit le résultat (succès ou erreur).
    let result = async {
        let manifest = manifest_state
            .0
            .lock()
            .map_err(|error| error.to_string())?
            .clone()
            .ok_or("Le manifest n’est pas chargé")?;
        let (instance_id, java_path, server_id) = {
            let config = config.lock().map_err(|error| error.to_string())?;
            (
                config
                    .selected_instance
                    .clone()
                    .ok_or("Aucune instance sélectionnée")?,
                config.java_path.clone(),
                config.selected_server_id.clone(),
            )
        };
        // Vérifie juste que l'instance existe.
        Instance::load(&paths.profiles, &instance_id)?;
        let server = manifest.modpack.find_server(server_id.as_deref());
        let java = manifest
            .modpack
            .java_for(server)
            .ok_or("Le manifest ne définit pas Java pour ce serveur")?;
        // Version minimale (par défaut = version recommandée) et version à installer.
        let minimum_major = java.minimum_version.unwrap_or(java.version);
        let target_major = java.version.max(minimum_major);
        let path = ensure_java(
            &app,
            &paths,
            java_path.as_deref(),
            target_major,
            minimum_major,
        )
        .await?;
        let major = java_major(&path).await.ok_or_else(|| {
            "Java a été trouvé, mais sa version ne peut pas être lue.".to_string()
        })?;
        Ok(JavaRuntimeInfo {
            path,
            major,
            required_major: minimum_major,
        })
    }
    .await;

    launching.0.store(false, Ordering::SeqCst);
    result
}

/// Cœur du lancement (voir le déroulé en haut du fichier).
/// `launch_lock` est remis à false par la tâche de surveillance quand le jeu se ferme.
async fn run(
    app: &AppHandle,
    paths: &AppPaths,
    config: &Mutex<Config>,
    auth: &AuthState,
    manifest: &LauncherManifest,
    server_id: Option<&str>,
    launch_lock: Arc<AtomicBool>,
) -> Result<(), String> {
    // Copie des réglages utiles (le verrou est relâché à la fin du bloc).
    let (id, java_path, ram_mb, installation_dir) = {
        let config = config.lock().map_err(|e| e.to_string())?;
        (
            config
                .selected_instance
                .clone()
                .ok_or("Aucune instance sélectionnée")?,
            config.java_path.clone(),
            config.ram_mb,
            config.installation_dir.clone(),
        )
    };
    // Vérifie la session avant tout téléchargement pour échouer vite.
    emit(app, "auth", "Vérification du compte Heretic…");
    let (session, profile) = session_for_launch(auth, paths).await?;

    // --- Configuration du serveur choisi (avec héritage depuis le modpack) ---
    let selected_server = manifest.modpack.find_server(server_id).cloned();
    let server = selected_server.as_ref();
    let minecraft = manifest
        .modpack
        .minecraft_for(server)
        .ok_or("Le manifest ne définit pas Minecraft pour ce serveur")?;
    let loader = manifest
        .modpack
        .loader_for(server)
        .ok_or("Le manifest ne définit pas le loader pour ce serveur")?;
    let java = manifest
        .modpack
        .java_for(server)
        .ok_or("Le manifest ne définit pas Java pour ce serveur")?;
    let mods = manifest.modpack.mods_for(server);
    let server_address = manifest.modpack.server_address(server);

    // Applique ces réglages à l'instance (en mémoire ; sauvegardée par `prepare`).
    let mut instance = crate::storage::instance::Instance::load(&paths.profiles, &id)?;
    instance.minecraft_version = minecraft.version.as_string();
    instance.loader = loader.loader_type.clone();
    instance.loader_version = loader.version.clone();
    instance.server_address = server_address.clone();
    // Identifiant de dossier du serveur ; à défaut, l'id du modpack.
    let fallback_server_id = manifest.modpack.id.as_string();
    let server_id = selected_server
        .as_ref()
        .map(|server| server.id.as_str())
        .filter(|server_id| !server_id.is_empty())
        .unwrap_or(&fallback_server_id);
    let installation_root = installation_dir.as_deref().map(Path::new);
    let game_dir = paths.client_game_dir(&instance, server_id, installation_root);
    let is_first_server = manifest.modpack.servers.first().is_none_or(|first| {
        selected_server
            .as_ref()
            .is_none_or(|server| first.id == server.id)
    });
    // --- Migration des anciennes données (copie de fichiers = opération bloquante) ---
    // `spawn_blocking` exige des données « possédées » (pas d'emprunts) : d'où ces clones.
    let migration_paths = paths.clone();
    let migration_instance = instance.clone();
    let migration_server_id = server_id.to_owned();
    let migration_destination = game_dir.clone();
    let migration_root = installation_root.map(Path::to_path_buf);
    tokio::task::spawn_blocking(move || {
        migration_paths.migrate_legacy_client_data(
            &migration_instance,
            &migration_server_id,
            migration_root.as_deref(),
            &migration_destination,
            is_first_server,
        )
    })
    .await
    .map_err(|error| format!("Migration du dossier Minecraft échouée : {error}"))??;
    // --- Installation du jeu puis des mods ---
    let prepared = prepare(app, paths, instance, Some(&game_dir)).await?;
    sync_manifest_mods(app, mods, &loader.loader_type, &prepared.game_dir).await?;
    // --- Java ---
    let required_java = java.minimum_version.unwrap_or(java.version);
    let target_java = java.version.max(required_java);

    let java_path = ensure_java(app, paths, java_path.as_deref(), target_java, required_java)
        .await
        .map_err(|error| {
            format!("{error} Le manifest demande Java {target_java} (minimum {required_java}).")
        })?;

    // --- authlib-injector ---
    let authlib_injector = authlib_injector::ensure(app, paths).await?;
    // Les métadonnées du serveur d'authentification sont fournies d'avance à l'agent
    // (encodées en Base64) pour lui éviter une requête réseau au démarrage du jeu.
    let metadata = yggdrasil::fetch_metadata(&http_client()?, &session.server_url).await?;
    let agent_args = vec![
        // -javaagent:<chemin du jar>=<URL du serveur Yggdrasil>
        format!(
            "-javaagent:{}={}",
            authlib_injector.display(),
            session.server_url
        ),
        format!(
            "-Dauthlibinjector.yggdrasil.prefetched={}",
            STANDARD.encode(metadata)
        ),
    ];
    let identity = LaunchIdentity {
        name: profile.name,
        uuid: profile.id,
        access_token: session.access_token,
    };

    // --- Démarrage du processus Java ---
    let args = build_game_arguments(
        &prepared,
        &identity,
        agent_args,
        ram_mb,
        &paths.libraries,
        server_address.as_deref(),
    )?;
    // `java_command` : pas de fenêtre de console sous Windows (voir sa documentation).
    let mut child = java_command(&java_path)
        .args(args)
        // Le dossier courant du jeu = son dossier de jeu (mondes, options…).
        .current_dir(&prepared.game_dir)
        // On capture la sortie standard et la sortie d'erreur pour les écrire dans des logs.
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Impossible de démarrer Minecraft : {error}"))?;

    // --- Fichiers de logs : logs/launcher/<instance>/<serveur>/<horodatage>-stdout.log ---
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let server_key = server_id.to_owned();
    let log_dir = paths.logs.join(&prepared.instance.id).join(&server_key);
    tokio::fs::create_dir_all(&log_dir)
        .await
        .map_err(|error| format!("Impossible de créer le dossier de logs : {error}"))?;
    // Rotation : liste les logs existants avec leur date de modification…
    let mut existing_logs = tokio::fs::read_dir(&log_dir)
        .await
        .map_err(|error| error.to_string())?;
    let mut log_files = Vec::new();
    while let Some(entry) = existing_logs
        .next_entry()
        .await
        .map_err(|error| error.to_string())?
    {
        if entry
            .file_type()
            .await
            .map_err(|error| error.to_string())?
            .is_file()
        {
            let modified = entry
                .metadata()
                .await
                .map_err(|error| error.to_string())?
                .modified()
                .unwrap_or(UNIX_EPOCH);
            log_files.push((modified, entry.path()));
        }
    }
    // …trie du plus récent au plus ancien et supprime tout au-delà des 39 plus récents
    // (avec les 2 nouveaux fichiers ci-dessous, cela garde environ 20 lancements).
    log_files.sort_by(|left, right| right.0.cmp(&left.0));
    for (_, old_log) in log_files.into_iter().skip(39) {
        let _ = tokio::fs::remove_file(old_log).await;
    }
    // Identifiant du lancement = horodatage en millisecondes.
    let launch_id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or_default();
    let stdout_path = log_dir.join(format!("{launch_id}-stdout.log"));
    let stderr_path = log_dir.join(format!("{launch_id}-stderr.log"));
    let monitor_app = app.clone();
    // Tâche de fond qui vit aussi longtemps que le jeu : elle recopie les sorties dans les
    // fichiers de logs, attend la fermeture du jeu, puis libère le verrou et prévient l'interface.
    tauri::async_runtime::spawn(async move {
        let stdout_task = tokio::spawn(async move {
            if let Some(mut output) = stdout {
                if let Ok(mut log) = tokio::fs::File::create(stdout_path).await {
                    let _ = tokio::io::copy(&mut output, &mut log).await;
                }
            }
        });
        let stderr_task = tokio::spawn(async move {
            if let Some(mut output) = stderr {
                if let Ok(mut log) = tokio::fs::File::create(stderr_path).await {
                    let _ = tokio::io::copy(&mut output, &mut log).await;
                }
            }
        });

        // Attend que Minecraft se ferme.
        let result = child.wait().await;
        let _ = stdout_task.await;
        let _ = stderr_task.await;
        // Le joueur peut relancer le jeu.
        launch_lock.store(false, Ordering::SeqCst);
        match result {
            Ok(status) => {
                // Code de sortie (0 = fermeture normale) ; « inconnu » si le processus a été tué.
                let message = format!(
                    "Minecraft s’est fermé (code {}).",
                    status
                        .code()
                        .map_or_else(|| "inconnu".into(), |code| code.to_string())
                );
                let _ = monitor_app.emit(
                    "launch-progress",
                    Progress {
                        step: "stopped",
                        message,
                    },
                );
            }
            Err(error) => {
                let _ = monitor_app.emit(
                    "launch-progress",
                    Progress {
                        step: "error",
                        message: format!("Erreur du processus Minecraft : {error}"),
                    },
                );
            }
        }
    });

    // Le jeu est lancé : la commande se termine tout de suite (sans attendre la fermeture du jeu).
    let _ = app.emit(
        "launch-progress",
        Progress {
            step: "started",
            message: "Minecraft a démarré.".into(),
        },
    );
    println!(
        "Minecraft démarré : {}, version {}, logs dans {:?}",
        prepared.instance.name, prepared.meta.id, paths.logs
    );
    Ok(())
}

/// Copie locale de la structure de progression (même format que `prepare::Progress`).
#[derive(Clone, serde::Serialize)]
struct Progress {
    step: &'static str,
    message: String,
}

/// Commande appelée par le bouton « Jouer ».
/// `server_id` : serveur choisi dans l'interface ; à défaut, celui mémorisé dans la config.
#[tauri::command]
pub async fn launch_instance(
    server_id: Option<String>,
    app: AppHandle,
    paths: State<'_, AppPaths>,
    config: State<'_, Mutex<Config>>,
    launching: State<'_, LaunchState>,
    manifest_state: State<'_, ManifestState>,
    auth: State<'_, AuthState>,
) -> Result<(), String> {
    // Refuse un double clic / un second lancement pendant que le premier est en cours.
    if launching.0.swap(true, Ordering::SeqCst) {
        return Err("Un lancement est déjà en cours".into());
    }
    let lock = launching.0.clone();
    // Le manifest doit avoir été chargé au démarrage de l'interface.
    let manifest = match manifest_state
        .0
        .lock()
        .map_err(|error| error.to_string())?
        .clone()
    {
        Some(manifest) => manifest,
        None => {
            lock.store(false, Ordering::SeqCst);
            return Err("Le manifest n’est pas chargé".into());
        }
    };
    let server_id = server_id.or_else(|| {
        config
            .lock()
            .ok()
            .and_then(|config| config.selected_server_id.clone())
    });
    let result = run(
        &app,
        &paths,
        &config,
        &auth,
        &manifest,
        server_id.as_deref(),
        lock.clone(),
    )
    .await;
    // En cas d'erreur, le jeu n'a pas démarré : on libère le verrou ici.
    // En cas de succès, c'est la tâche de surveillance qui le libérera à la fermeture du jeu.
    if result.is_err() {
        lock.store(false, Ordering::SeqCst);
    }
    result
}
