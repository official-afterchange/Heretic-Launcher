//! Authentification Yggdrasil (Heretic IDP) et authlib-injector.

pub mod authlib_injector;
pub mod yggdrasil;

use std::{path::PathBuf, time::Duration};

use serde::{Deserialize, Serialize};

use crate::storage::{json, paths::AppPaths};

/// URL de l'API Yggdrasil par défaut (instance Docker locale de Heretic-IDP).
const DEFAULT_AUTH_URL: &str = "http://localhost:25570";

/// Racine de l'API Yggdrasil, sans slash final. Surchargée par `HERETIC_AUTH_URL`.
pub fn auth_server_url() -> String {
    std::env::var("HERETIC_AUTH_URL")
        .ok()
        .map(|url| url.trim().trim_end_matches('/').to_owned())
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| DEFAULT_AUTH_URL.to_owned())
}

pub fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("Heretic Launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameProfile {
    pub id: String,
    pub name: String,
}

/// Session persistée sur disque. Le mot de passe n'est jamais stocké.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthSession {
    pub server_url: String,
    pub access_token: String,
    pub client_token: String,
    #[serde(default)]
    pub selected_profile: Option<GameProfile>,
    #[serde(default)]
    pub available_profiles: Vec<GameProfile>,
}

/// Session courante, protégée par un mutex async car elle est tenue pendant les appels réseau.
pub struct AuthState(pub tokio::sync::Mutex<Option<AuthSession>>);

fn session_file(paths: &AppPaths) -> PathBuf {
    paths.state.join("auth.json")
}

pub fn load_session(paths: &AppPaths) -> Result<Option<AuthSession>, String> {
    let session: Option<AuthSession> = json::load_or_create(&session_file(paths))?;
    // Une session émise par un autre serveur d'authentification n'est plus utilisable.
    Ok(session.filter(|session| session.server_url == auth_server_url()))
}

pub fn save_session(paths: &AppPaths, session: Option<&AuthSession>) -> Result<(), String> {
    json::save(&session_file(paths), &session)
}

/// Vérifie la session avant un lancement et la rafraîchit si le jeton a expiré.
/// Renvoie la session à jour avec un profil sélectionné.
pub async fn session_for_launch(
    state: &AuthState,
    paths: &AppPaths,
) -> Result<(AuthSession, GameProfile), String> {
    let mut guard = state.0.lock().await;
    let session = guard
        .clone()
        .ok_or("Connecte-toi à ton compte Heretic dans la page Compte avant de jouer.")?;
    let profile = session
        .selected_profile
        .clone()
        .ok_or("Choisis un profil de jeu dans la page Compte avant de jouer.")?;

    let client = http_client()?;
    if yggdrasil::validate(&client, &session).await? {
        return Ok((session, profile));
    }

    match yggdrasil::refresh(&client, &session, None).await {
        Ok(refreshed) => {
            save_session(paths, Some(&refreshed))?;
            *guard = Some(refreshed.clone());
            let profile = refreshed.selected_profile.clone().unwrap_or(profile);
            Ok((refreshed, profile))
        }
        Err(yggdrasil::YggdrasilError::Rejected(_)) => {
            save_session(paths, None)?;
            *guard = None;
            Err("Ta session a expiré. Reconnecte-toi dans la page Compte.".into())
        }
        Err(error) => Err(error.to_string()),
    }
}
