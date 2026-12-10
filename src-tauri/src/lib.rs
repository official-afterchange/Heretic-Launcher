// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Liens heretic:// (connexion par le site) ajoutés via Claude Code le 09/12/2026.
// ============================================================================

// Cœur du backend Rust du launcher.
// Ce fichier déclare les modules, construit l'application Tauri, initialise l'état partagé
// (chemins, configuration, session, etc.) et enregistre toutes les « commandes » que
// l'interface React peut appeler via `invoke("nom_de_la_commande", ...)`.

// --- Déclaration des modules (chaque `mod x;` correspond à un dossier `src/x/`) ---
mod auth; //       connexion au compte Heretic (Yggdrasil) + agent authlib-injector
mod commands; //   fonctions exposées au frontend (#[tauri::command])
mod launcher; //   téléchargement des fichiers Minecraft et préparation du lancement
mod storage; //    lecture/écriture des fichiers JSON sur disque et gestion des dossiers

// Arc = pointeur partagé entre threads ; Mutex = verrou pour modifier une donnée partagée ;
// AtomicBool = booléen modifiable sans verrou (utilisé pour « un jeu est-il en cours de lancement ? »).
use std::sync::{Arc, Mutex, atomic::AtomicBool};
use storage::{config::Config, instance::Instance, paths::AppPaths};
// `Manager` apporte la méthode `app.manage(...)` qui enregistre un état global.
use tauri::Manager;
// `deep_link()` : liens `heretic://` ouverts par le site après la connexion.
use tauri_plugin_deep_link::DeepLinkExt;

use crate::{
    auth::{AuthState, web_login::WebLoginState},
    commands::launch::LaunchState,
    launcher::manifest::ManifestState,
};

/// Fonction de démarrage appelée par `main.rs`.
/// L'attribut ci-dessous la marque aussi comme point d'entrée sur mobile (inutilisé ici, mais requis par le gabarit Tauri).
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // En mode développement uniquement : charge les variables du fichier `.env`.
    load_dev_env();

    tauri::Builder::default()
        // Plugin « instance unique » (à enregistrer EN PREMIER) : quand le site ouvre un lien
        // `heretic://`, Windows lance un second launcher ; celui-ci se ferme aussitôt et transmet
        // le lien au launcher déjà ouvert (option « deep-link » du plugin), qu'on ramène devant.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        // Plugin « deep-link » : reçoit les liens `heretic://` (schéma déclaré dans tauri.conf.json).
        .plugin(tauri_plugin_deep_link::init())
        // Plugin « opener » : ouvrir des liens/dossiers avec l'application par défaut du système.
        .plugin(tauri_plugin_opener::init())
        // Plugin « dialog » : boîtes de dialogue natives (choisir un dossier, des fichiers…).
        .plugin(tauri_plugin_dialog::init())
        // `setup` est exécuté une seule fois, au démarrage, avant l'ouverture de la fenêtre.
        .setup(|app| {
            // Associe les liens `heretic://` à ce launcher dans Windows (clé de registre de
            // l'utilisateur). Utile surtout en dev : la version installée est aussi associée
            // par l'installateur. Un échec n'empêche pas le launcher de démarrer.
            #[cfg(any(windows, target_os = "linux"))]
            if let Err(error) = app.deep_link().register_all() {
                eprintln!("Impossible d'associer les liens heretic:// au launcher : {error}");
            }
            // Chaque lien reçu est traité en tâche de fond (requête réseau pour échanger le code).
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    tauri::async_runtime::spawn(commands::account::handle_deep_link(
                        handle.clone(),
                        url,
                    ));
                }
            });

            // Calcule tous les chemins utilisés par le launcher (dossier racine, profils, cache…).
            let paths = AppPaths::new(app.handle())?;
            // Crée les dossiers manquants ; renvoie `true` si c'est le tout premier lancement.
            let first_launch = paths.ensure()?;
            if first_launch {
                println!("Premier lancement : dossiers créés dans {:?}", paths.root);
            }

            // Charge `config.json` (ou le crée avec les valeurs par défaut s'il n'existe pas).
            let mut config = Config::load_or_create(&paths.config)?;
            // Recharge la session de connexion sauvegardée. Si le fichier est corrompu,
            // on affiche l'erreur et on démarre simplement « déconnecté » au lieu de planter.
            let session = auth::load_session(&paths).unwrap_or_else(|error| {
                eprintln!("Session d'authentification illisible : {error}");
                None
            });

            // Liste les instances (profils de jeu) présentes dans le dossier des profils.
            let instances = Instance::list(&paths.profiles)?;

            // Vérifie que l'instance mémorisée comme « sélectionnée » existe toujours
            // (elle a pu être supprimée à la main dans l'explorateur de fichiers).
            let selected_ok = config
                .selected_instance
                .as_ref()
                .is_some_and(|id| instances.iter().any(|i| &i.id == id));
            // Si elle n'existe plus, on sélectionne la première instance disponible et on sauvegarde.
            if !selected_ok && !instances.is_empty() {
                config.selected_instance = Some(instances[0].id.clone());
                config.save(&paths.config)?;
            }

            // --- Enregistrement de l'état global ---
            // Chaque valeur passée à `manage` devient accessible dans les commandes
            // via un paramètre `State<'_, Type>`. Tauri retrouve l'état grâce à son type.
            app.manage(paths);
            // Configuration protégée par un Mutex car plusieurs commandes peuvent la modifier.
            app.manage(Mutex::new(config));
            // Indicateur « lancement en cours » (false au départ) pour empêcher un double lancement.
            app.manage(LaunchState(Arc::new(AtomicBool::new(false))));
            // Cache du manifest des serveurs (vide tant qu'il n'a pas été téléchargé).
            app.manage(ManifestState(Mutex::new(None)));
            // Session de connexion ; Mutex *asynchrone* (tokio) car il est gardé pendant des requêtes réseau.
            app.manage(AuthState(tokio::sync::Mutex::new(session)));
            // Connexion par le site en cours (aucune au départ).
            app.manage(WebLoginState::default());
            Ok(())
        })
        // Liste de toutes les commandes appelables depuis le frontend avec `invoke(...)`.
        // Une commande non listée ici est invisible pour l'interface.
        .invoke_handler(tauri::generate_handler![
            // Statut (en ligne, joueurs…) d'un serveur Minecraft.
            commands::minecraft::get_server_status,
            // Lecture / écriture de la configuration générale.
            commands::config::get_config,
            commands::config::set_config,
            // Page Paramètres : dossier d'installation, mods locaux.
            commands::settings::get_settings_data,
            commands::settings::set_installation_directory,
            commands::settings::add_local_mods,
            commands::settings::remove_local_mod,
            // Gestion des instances (profils de jeu).
            commands::instance::list_instances,
            commands::instance::get_selected_instance,
            commands::instance::create_instance,
            commands::instance::select_instance,
            commands::instance::delete_instance,
            // Manifest des serveurs / modpacks.
            launcher::manifest::get_launcher_manifest,
            // Lancement du jeu et détection/installation de Java.
            commands::launch::launch_instance,
            commands::launch::detect_or_install_java,
            // Compte Heretic : connexion par le site, choix du profil, déconnexion, skin.
            commands::account::get_account,
            commands::account::start_web_login,
            commands::account::cancel_web_login,
            commands::account::select_profile,
            commands::account::logout,
            commands::account::get_account_skin,
        ])
        // `generate_context!` embarque la configuration de `tauri.conf.json` dans le binaire.
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// En dev, charge le `.env` à la racine du projet (les variables déjà définies sont prioritaires).
/// En release, le fichier n'est pas lu au lancement : ses valeurs sont déjà intégrées au binaire par build.rs.
fn load_dev_env() {
    // Ce bloc n'est compilé qu'en mode debug (`npm run tauri dev`) ; il disparaît du binaire release.
    #[cfg(debug_assertions)]
    {
        // `CARGO_MANIFEST_DIR` = dossier `src-tauri/` au moment de la compilation ;
        // `../.env` remonte donc à la racine du projet.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
        match dotenvy::from_path(&path) {
            Ok(()) => println!("Variables chargées depuis {}", path.display()),
            // Pas de `.env` : ce n'est pas une erreur, on utilise les valeurs par défaut.
            Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
            // Fichier présent mais mal formé : on prévient sans bloquer le démarrage.
            Err(error) => eprintln!("Fichier .env illisible : {error}"),
        }
    }
}
