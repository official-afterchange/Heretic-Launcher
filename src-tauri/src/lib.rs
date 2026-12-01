mod auth;
mod commands;
mod launcher;
mod storage;

use std::sync::{Arc, Mutex, atomic::AtomicBool};
use storage::{config::Config, instance::Instance, paths::AppPaths};
use tauri::Manager;

use crate::{auth::AuthState, commands::launch::LaunchState, launcher::manifest::ManifestState};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    load_dev_env();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let paths = AppPaths::new(app.handle())?;
            let first_launch = paths.ensure()?;
            if first_launch {
                println!("Premier lancement : dossiers créés dans {:?}", paths.root);
            }

            let mut config = Config::load_or_create(&paths.config)?;
            let session = auth::load_session(&paths).unwrap_or_else(|error| {
                eprintln!("Session d'authentification illisible : {error}");
                None
            });

            let instances = Instance::list(&paths.profiles)?;

            let selected_ok = config
                .selected_instance
                .as_ref()
                .is_some_and(|id| instances.iter().any(|i| &i.id == id));
            if !selected_ok && !instances.is_empty() {
                config.selected_instance = Some(instances[0].id.clone());
                config.save(&paths.config)?;
            }

            app.manage(paths);
            app.manage(Mutex::new(config));
            app.manage(LaunchState(Arc::new(AtomicBool::new(false))));
            app.manage(ManifestState(Mutex::new(None)));
            app.manage(AuthState(tokio::sync::Mutex::new(session)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::minecraft::get_server_status,
            commands::config::get_config,
            commands::config::set_config,
            commands::settings::get_settings_data,
            commands::settings::set_installation_directory,
            commands::settings::add_local_mods,
            commands::settings::remove_local_mod,
            commands::instance::list_instances,
            commands::instance::get_selected_instance,
            commands::instance::create_instance,
            commands::instance::select_instance,
            commands::instance::delete_instance,
            launcher::manifest::get_launcher_manifest,
            commands::launch::launch_instance,
            commands::launch::detect_or_install_java,
            commands::account::get_account,
            commands::account::login,
            commands::account::select_profile,
            commands::account::logout,
            commands::account::get_account_skin,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// En dev, charge le `.env` à la racine du projet (les variables déjà définies sont prioritaires).
/// Ignoré dans les builds release : seules les variables d'environnement réelles comptent.
fn load_dev_env() {
    #[cfg(debug_assertions)]
    {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
        match dotenvy::from_path(&path) {
            Ok(()) => println!("Variables chargées depuis {}", path.display()),
            Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("Fichier .env illisible : {error}"),
        }
    }
}
