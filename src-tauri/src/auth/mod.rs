// ============================================================================
//  Fichier généré par Claude (Anthropic), via Claude Code.
//  Créé dans le commit 5d46435 « feat(auth): add Heretic IDP login,
//  authenticated launch and server news » (30/11/2026).
//  Connexion par le site ajoutée via Claude Code le 09/12/2026.
// ============================================================================

//! Authentification Yggdrasil (Heretic IDP) et authlib-injector.
//!
//! Vue d'ensemble :
//! - `yggdrasil.rs` parle à l'API d'authentification (connexion, validation, rafraîchissement…).
//! - `web_login.rs` gère la connexion en passant par le site (lien `heretic://` de retour).
//! - `authlib_injector.rs` télécharge l'agent Java qui redirige Minecraft vers notre serveur
//!   d'authentification au lieu de celui de Mojang.
//! - Ce fichier-ci gère la session (sauvegarde sur disque, vérification avant de jouer).

pub mod authlib_injector;
pub mod web_login;
pub mod yggdrasil;

use std::{path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};

use crate::storage::{json, paths::AppPaths};

/// URL de l'API Yggdrasil par défaut : celle du `.env` au moment de la compilation (intégrée par
/// build.rs), sinon l'instance Docker locale de Heretic-IDP.
const DEFAULT_AUTH_URL: &str = match option_env!("HERETIC_AUTH_URL_BUILD") {
    Some(url) => url,
    None => "http://localhost:8082",
};

/// Racine de l'API Yggdrasil, sans slash final. Surchargée par `HERETIC_AUTH_URL`.
pub fn auth_server_url() -> String {
    std::env::var("HERETIC_AUTH_URL")
        // Variable absente → `None`.
        .ok()
        // Nettoie les espaces et le « / » final pour pouvoir concaténer « /authserver/... » ensuite.
        .map(|url| url.trim().trim_end_matches('/').to_owned())
        // Une variable définie mais vide est traitée comme absente.
        .filter(|url| !url.is_empty())
        // Sinon, valeur par défaut.
        .unwrap_or_else(|| DEFAULT_AUTH_URL.to_owned())
}

/// Chemin de l'API Yggdrasil sur le site Heretic IDP (sa page d'accueil est à la racine).
const YGGDRASIL_ROOT: &str = "/api/yggdrasil";

/// Racine du site Heretic IDP (pages compte, `/api/launcher/token`), sans slash final.
/// `HERETIC_AUTH_URL` peut viser la racine du site ou directement `/api/yggdrasil` :
/// dans le second cas, on retire ce suffixe.
pub fn site_url() -> String {
    let auth = auth_server_url();
    auth.strip_suffix(YGGDRASIL_ROOT)
        .map(str::to_owned)
        .unwrap_or(auth)
}

/// Crée le client HTTP utilisé pour toutes les requêtes d'authentification.
pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        // User-Agent du type « Heretic Launcher/0.1.0 » (version lue dans Cargo.toml à la compilation).
        .user_agent(concat!("Heretic Launcher/", env!("CARGO_PKG_VERSION")))
        // 15 s max pour établir la connexion, 30 s max pour la requête complète :
        // évite que l'interface reste bloquée si le serveur ne répond pas.
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())
}

/// Un profil de jeu (= un pseudo Minecraft) rattaché au compte.
/// `id` est l'UUID du joueur sans tirets, `name` son pseudo.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
}

/// Session persistée sur disque. Le mot de passe n'est jamais stocké.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthSession {
    /// Serveur qui a émis la session (sert à l'invalider si `HERETIC_AUTH_URL` change).
    pub server_url: String,
    /// Jeton d'accès : prouve au serveur que l'on est connecté. Il expire au bout d'un moment.
    pub access_token: String,
    /// Identifiant aléatoire du launcher, lié au jeton (requis par le protocole Yggdrasil).
    pub client_token: String,
    /// Profil de jeu actuellement choisi (`None` tant que l'utilisateur n'en a pas choisi).
    #[serde(default)]
    pub selected_profile: Option<GameProfile>,
    /// Tous les profils disponibles sur le compte.
    #[serde(default)]
    pub available_profiles: Vec<GameProfile>,
}

/// Session courante, protégée par un mutex async car elle est tenue pendant les appels réseau.
/// (Un `std::sync::Mutex` ne doit pas être gardé à travers un `.await`.)
pub struct AuthState(pub tokio::sync::Mutex<Option<AuthSession>>);

/// Chemin du fichier où la session est sauvegardée : `<state>/auth.json`.
fn session_file(paths: &AppPaths) -> PathBuf {
    paths.state.join("auth.json")
}

/// Relit la session sauvegardée au démarrage du launcher.
pub fn load_session(paths: &AppPaths) -> Result<Option<AuthSession>, String> {
    // Si le fichier n'existe pas, il est créé avec `null` → `None` (déconnecté).
    let session: Option<AuthSession> = json::load_or_create(&session_file(paths))?;
    // Une session émise par un autre serveur d'authentification n'est plus utilisable.
    Ok(session.filter(|session| session.server_url == auth_server_url()))
}

/// Sauvegarde la session sur disque ; `None` écrit `null` (= déconnexion).
pub fn save_session(paths: &AppPaths, session: Option<&AuthSession>) -> Result<(), String> {
    json::save(&session_file(paths), &session)
}

/// Vérifie la session avant un lancement et la rafraîchit si le jeton a expiré.
/// Renvoie la session à jour avec un profil sélectionné.
pub async fn session_for_launch(
    state: &AuthState,
    paths: &AppPaths,
) -> Result<(AuthSession, GameProfile), String> {
    // On garde le verrou pendant toute la fonction pour éviter que deux vérifications
    // (ou une déconnexion) ne se croisent.
    let mut guard = state.0.lock().await;
    // Pas de session → l'utilisateur n'est pas connecté.
    let session = guard
        .clone()
        .ok_or("Connecte-toi à ton compte Heretic dans la page Compte avant de jouer.")?;
    // Connecté mais aucun profil de jeu choisi.
    let profile = session
        .selected_profile
        .clone()
        .ok_or("Choisis un profil de jeu dans la page Compte avant de jouer.")?;

    // 1) Le jeton est-il encore valide ? Si oui, on peut jouer tout de suite.
    let client = http_client()?;
    if yggdrasil::validate(&client, &session).await? {
        return Ok((session, profile));
    }

    // 2) Jeton expiré : on demande un nouveau jeton au serveur (« refresh »).
    match yggdrasil::refresh(&client, &session, None).await {
        Ok(refreshed) => {
            // Succès : on sauvegarde la nouvelle session sur disque et en mémoire.
            save_session(paths, Some(&refreshed))?;
            *guard = Some(refreshed.clone());
            // Le serveur renvoie normalement le profil ; sinon on garde l'ancien.
            let profile = refreshed.selected_profile.clone().unwrap_or(profile);
            Ok((refreshed, profile))
        }
        // Le serveur refuse : la session est morte, on l'efface et on demande de se reconnecter.
        Err(yggdrasil::YggdrasilError::Rejected(_)) => {
            save_session(paths, None)?;
            *guard = None;
            Err("Ta session a expiré. Reconnecte-toi dans la page Compte.".into())
        }
        // Autre erreur (réseau…) : on garde la session, l'utilisateur pourra réessayer.
        Err(error) => Err(error.to_string()),
    }
}
