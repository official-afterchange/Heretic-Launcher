use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use tauri::State;

use crate::{
    auth::{
        AuthSession, AuthState, GameProfile, auth_server_url, http_client, save_session, yggdrasil,
    },
    storage::paths::AppPaths,
};

/// Vue de la session pour l'interface : le jeton d'accès n'est jamais exposé au webview.
#[derive(Serialize)]
pub struct AccountInfo {
    server_url: String,
    logged_in: bool,
    profile: Option<GameProfile>,
    profiles: Vec<GameProfile>,
}

impl AccountInfo {
    fn from_session(session: Option<&AuthSession>) -> Self {
        Self {
            server_url: auth_server_url(),
            logged_in: session.is_some(),
            profile: session.and_then(|session| session.selected_profile.clone()),
            profiles: session
                .map(|session| session.available_profiles.clone())
                .unwrap_or_default(),
        }
    }
}

#[tauri::command]
pub async fn get_account(auth: State<'_, AuthState>) -> Result<AccountInfo, String> {
    Ok(AccountInfo::from_session(auth.0.lock().await.as_ref()))
}

#[tauri::command]
pub async fn login(
    login: String,
    password: String,
    auth: State<'_, AuthState>,
    paths: State<'_, AppPaths>,
) -> Result<AccountInfo, String> {
    let login = login.trim();
    if login.is_empty() || password.is_empty() {
        return Err("Renseigne ton identifiant et ton mot de passe.".into());
    }
    let client = http_client()?;
    let session = yggdrasil::authenticate(&client, &auth_server_url(), login, &password).await?;

    let mut guard = auth.0.lock().await;
    if let Some(previous) = guard.take() {
        yggdrasil::invalidate(&client, &previous).await;
    }
    save_session(&paths, Some(&session))?;
    let info = AccountInfo::from_session(Some(&session));
    *guard = Some(session);
    Ok(info)
}

/// Lie un profil au jeton. Le serveur ne l'accepte que si aucun profil n'est encore lié.
#[tauri::command]
pub async fn select_profile(
    profile_id: String,
    auth: State<'_, AuthState>,
    paths: State<'_, AppPaths>,
) -> Result<AccountInfo, String> {
    let mut guard = auth.0.lock().await;
    let session = guard.clone().ok_or("Aucun compte connecté.")?;
    if session
        .selected_profile
        .as_ref()
        .is_some_and(|profile| profile.id == profile_id)
    {
        return Ok(AccountInfo::from_session(Some(&session)));
    }
    if session.selected_profile.is_some() {
        return Err("Déconnecte-toi puis reconnecte-toi pour changer de profil.".into());
    }
    let profile = session
        .available_profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
        .ok_or("Profil inconnu.")?;

    let client = http_client()?;
    let refreshed = yggdrasil::refresh(&client, &session, Some(&profile)).await?;
    save_session(&paths, Some(&refreshed))?;
    let info = AccountInfo::from_session(Some(&refreshed));
    *guard = Some(refreshed);
    Ok(info)
}

#[tauri::command]
pub async fn logout(
    auth: State<'_, AuthState>,
    paths: State<'_, AppPaths>,
) -> Result<AccountInfo, String> {
    let mut guard = auth.0.lock().await;
    if let Some(session) = guard.take() {
        if let Ok(client) = http_client() {
            yggdrasil::invalidate(&client, &session).await;
        }
    }
    save_session(&paths, None)?;
    Ok(AccountInfo::from_session(None))
}

#[derive(Serialize)]
pub struct AccountSkin {
    /// PNG en data URL : évite les restrictions CORS du rendu WebGL.
    data_url: String,
    slim: bool,
}

const MAX_SKIN_BYTES: usize = 2 * 1024 * 1024;

#[tauri::command]
pub async fn get_account_skin(auth: State<'_, AuthState>) -> Result<Option<AccountSkin>, String> {
    let (server_url, profile_id) = {
        let guard = auth.0.lock().await;
        let Some(session) = guard.as_ref() else {
            return Ok(None);
        };
        let Some(profile) = session.selected_profile.as_ref() else {
            return Ok(None);
        };
        (session.server_url.clone(), profile.id.clone())
    };

    let client = http_client()?;
    let Some(skin) = yggdrasil::fetch_skin(&client, &server_url, &profile_id).await? else {
        return Ok(None);
    };
    let url = reqwest::Url::parse(&skin.url).map_err(|error| error.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Ok(None);
    }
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
    if bytes.len() > MAX_SKIN_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(None);
    }
    Ok(Some(AccountSkin {
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(&bytes)),
        slim: skin.slim,
    }))
}
