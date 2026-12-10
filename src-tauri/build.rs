// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Recompilation quand les icônes changent : ajoutée via Claude Code le 09/12/2026.
//  Valeurs du .env intégrées au binaire : ajoutées via Claude Code le 10/12/2026.
// ============================================================================

// Script de build Cargo : il est compilé et exécuté AVANT la compilation de la crate.
// `tauri_build::build()` lit `tauri.conf.json`, prépare les icônes, les permissions
// (`capabilities/`) et génère le code dont la macro `tauri::generate_context!()`
// (appelée dans `lib.rs`) a besoin. Sans ce fichier, l'application ne compile pas.

/// Variables du `.env` dont la valeur devient la valeur par défaut du launcher compilé.
/// Pour chacune, le code lit `option_env!("<NOM>_BUILD")` (voir auth/mod.rs et launcher/manifest.rs).
const BAKED_VARS: &[&str] = &["HERETIC_AUTH_URL", "HERETIC_MANIFEST_URL"];

fn main() {
    // Sous Windows, `icons/icon.ico` est intégré à l'exécutable par ce script, et c'est cette icône
    // que la fenêtre (donc la barre des tâches) affiche. Cargo ne relance un script de build que si
    // l'un des fichiers qu'il surveille change, et le dossier des icônes n'en faisait pas partie :
    // une icône remplacée gardait l'ancienne version dans l'exécutable. On le surveille donc aussi.
    println!("cargo:rerun-if-changed=icons");

    bake_env_defaults();

    tauri_build::build()
}

/// Intègre au binaire les valeurs de `BAKED_VARS`, pour que la version compilée (release)
/// utilise les mêmes adresses que le `.env`, sans fichier à côté de l'exécutable.
///
/// Ordre de priorité, au moment de la compilation :
/// 1. la variable d'environnement du shell (c'est ce qu'utilise la CI, où il n'y a pas de `.env`) ;
/// 2. la valeur du fichier `.env` à la racine du projet ;
/// 3. rien : le code garde alors sa valeur par défaut (serveurs locaux).
///
/// Au lancement, une variable d'environnement réelle reste prioritaire sur la valeur intégrée.
fn bake_env_defaults() {
    // `CARGO_MANIFEST_DIR` = dossier `src-tauri/` ; le `.env` est à la racine du projet.
    let env_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.env");
    // Recompile si le `.env` change (ou apparaît), pour ne pas garder d'anciennes adresses.
    println!("cargo:rerun-if-changed={}", env_path.display());

    // Lit le `.env` SANS toucher aux variables d'environnement du script : on garde la main sur l'ordre
    // de priorité. Fichier absent ou illisible → liste vide (avec un avertissement s'il est mal formé).
    let file_vars: Vec<(String, String)> = match dotenvy::from_path_iter(&env_path) {
        Ok(iter) => iter.filter_map(Result::ok).collect(),
        Err(dotenvy::Error::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Vec::new()
        }
        Err(error) => {
            println!("cargo:warning=Fichier .env illisible : {error}");
            Vec::new()
        }
    };

    for name in BAKED_VARS {
        // Recompile aussi si la variable du shell change.
        println!("cargo:rerun-if-env-changed={name}");

        // Une valeur vide compte comme absente (la CI passe une chaîne vide si la variable n'est pas réglée).
        let from_shell = std::env::var(name)
            .ok()
            .filter(|value| !value.trim().is_empty());
        let from_file = file_vars
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.trim().is_empty());

        if let Some(value) = from_shell.or(from_file) {
            // `rustc-env` rend la valeur lisible par `option_env!` dans le code de l'application.
            println!("cargo:rustc-env={name}_BUILD={}", value.trim());
        }
    }
}
