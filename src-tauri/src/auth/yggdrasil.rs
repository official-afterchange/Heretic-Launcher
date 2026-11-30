//! Client minimal de l'API Yggdrasil (authserver / sessionserver).

use std::fmt;

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::json;

use super::{AuthSession, GameProfile};

#[derive(Debug)]
pub enum YggdrasilError {
    /// Le serveur a refusé la requête (identifiants, jeton ou profil invalides).
    Rejected(String),
    /// Serveur injoignable ou réponse inattendue.
    Unavailable(String),
}

impl fmt::Display for YggdrasilError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected(message) | Self::Unavailable(message) => f.write_str(message),
        }
    }
}

impl From<YggdrasilError> for String {
    fn from(error: YggdrasilError) -> Self {
        error.to_string()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    error: Option<String>,
    error_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    access_token: String,
    client_token: String,
    #[serde(default)]
    available_profiles: Option<Vec<GameProfile>>,
    #[serde(default)]
    selected_profile: Option<GameProfile>,
}

fn unavailable(error: reqwest::Error) -> YggdrasilError {
    YggdrasilError::Unavailable(format!("Serveur d'authentification injoignable : {error}"))
}

fn translate(error: Option<&str>, message: Option<&str>) -> String {
    match (error, message) {
        (_, Some("Invalid credentials. Invalid username or password.")) => {
            "Identifiant ou mot de passe incorrect.".into()
        }
        // Réponse de Heretic-IDP quand la limite de tentatives est atteinte.
        (_, Some("Invalid credentials.")) => {
            "Trop de tentatives de connexion. Réessaie dans quelques minutes.".into()
        }
        (_, Some("Email address not verified. Check your inbox.")) => {
            "Adresse e-mail non vérifiée : clique sur le lien reçu par e-mail.".into()
        }
        (_, Some("Invalid token.")) => "Session invalide, reconnecte-toi.".into(),
        (_, Some("Invalid profile.")) => "Ce profil n'appartient pas à ton compte.".into(),
        (Some("TooManyRequests"), _) => {
            "Trop de tentatives de connexion. Réessaie dans quelques minutes.".into()
        }
        (_, Some(message)) if !message.is_empty() => message.to_owned(),
        (Some(error), _) => error.to_owned(),
        _ => "Requête refusée par le serveur d'authentification.".into(),
    }
}

async fn post(
    client: &reqwest::Client,
    url: String,
    body: serde_json::Value,
) -> Result<reqwest::Response, YggdrasilError> {
    let response = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(unavailable)?;
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body = response.json::<ErrorBody>().await.ok();
    let message = translate(
        body.as_ref().and_then(|body| body.error.as_deref()),
        body.as_ref().and_then(|body| body.error_message.as_deref()),
    );
    if status.is_client_error() {
        Err(YggdrasilError::Rejected(message))
    } else {
        Err(YggdrasilError::Unavailable(format!(
            "Le serveur d'authentification a répondu {status} : {message}"
        )))
    }
}

pub async fn authenticate(
    client: &reqwest::Client,
    server_url: &str,
    login: &str,
    password: &str,
) -> Result<AuthSession, YggdrasilError> {
    let response: AuthResponse = post(
        client,
        format!("{server_url}/authserver/authenticate"),
        json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": login,
            "password": password,
            "requestUser": false,
        }),
    )
    .await?
    .json()
    .await
    .map_err(unavailable)?;

    Ok(AuthSession {
        server_url: server_url.to_owned(),
        access_token: response.access_token,
        client_token: response.client_token,
        selected_profile: response.selected_profile,
        available_profiles: response.available_profiles.unwrap_or_default(),
    })
}

/// Rafraîchit le jeton ; `select` lie un profil à un jeton qui n'en a pas encore.
pub async fn refresh(
    client: &reqwest::Client,
    session: &AuthSession,
    select: Option<&GameProfile>,
) -> Result<AuthSession, YggdrasilError> {
    let mut body = json!({
        "accessToken": session.access_token,
        "clientToken": session.client_token,
    });
    if let Some(profile) = select {
        body["selectedProfile"] = json!({ "id": profile.id, "name": profile.name });
    }
    let response: AuthResponse = post(
        client,
        format!("{}/authserver/refresh", session.server_url),
        body,
    )
    .await?
    .json()
    .await
    .map_err(unavailable)?;

    Ok(AuthSession {
        server_url: session.server_url.clone(),
        access_token: response.access_token,
        client_token: response.client_token,
        selected_profile: response
            .selected_profile
            .or_else(|| session.selected_profile.clone()),
        available_profiles: response
            .available_profiles
            .unwrap_or_else(|| session.available_profiles.clone()),
    })
}

/// `Ok(true)` si le jeton est utilisable, `Ok(false)` s'il doit être rafraîchi.
pub async fn validate(client: &reqwest::Client, session: &AuthSession) -> Result<bool, String> {
    match post(
        client,
        format!("{}/authserver/validate", session.server_url),
        json!({
            "accessToken": session.access_token,
            "clientToken": session.client_token,
        }),
    )
    .await
    {
        Ok(_) => Ok(true),
        Err(YggdrasilError::Rejected(_)) => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

/// Révoque le jeton côté serveur (au mieux : les erreurs sont ignorées).
pub async fn invalidate(client: &reqwest::Client, session: &AuthSession) {
    let _ = post(
        client,
        format!("{}/authserver/invalidate", session.server_url),
        json!({
            "accessToken": session.access_token,
            "clientToken": session.client_token,
        }),
    )
    .await;
}

/// Métadonnées de l'API (`GET /`), transmises telles quelles à authlib-injector.
pub async fn fetch_metadata(client: &reqwest::Client, server_url: &str) -> Result<String, String> {
    let body = client
        .get(format!("{server_url}/"))
        .send()
        .await
        .map_err(|error| format!("Serveur d'authentification injoignable : {error}"))?
        .error_for_status()
        .map_err(|error| format!("Métadonnées Yggdrasil indisponibles : {error}"))?
        .text()
        .await
        .map_err(|error| error.to_string())?;
    serde_json::from_str::<serde_json::Value>(&body)
        .map_err(|error| format!("Métadonnées Yggdrasil invalides : {error}"))?;
    Ok(body)
}

pub struct Skin {
    pub url: String,
    pub slim: bool,
}

#[derive(Deserialize)]
struct SessionProfile {
    #[serde(default)]
    properties: Vec<ProfileProperty>,
}

#[derive(Deserialize)]
struct ProfileProperty {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct TexturesPayload {
    #[serde(default)]
    textures: Textures,
}

#[derive(Default, Deserialize)]
struct Textures {
    #[serde(rename = "SKIN")]
    skin: Option<Texture>,
}

#[derive(Deserialize)]
struct Texture {
    url: String,
    #[serde(default)]
    metadata: Option<TextureMetadata>,
}

#[derive(Deserialize)]
struct TextureMetadata {
    model: Option<String>,
}

/// Skin du profil (via le sessionserver), `None` si le joueur n'en a pas.
pub async fn fetch_skin(
    client: &reqwest::Client,
    server_url: &str,
    profile_id: &str,
) -> Result<Option<Skin>, String> {
    if !profile_id
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        return Err("Identifiant de profil invalide.".into());
    }
    let response = client
        .get(format!(
            "{server_url}/sessionserver/session/minecraft/profile/{profile_id}"
        ))
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    if response.status() == reqwest::StatusCode::NO_CONTENT {
        return Ok(None);
    }
    let profile: SessionProfile = response.json().await.map_err(|error| error.to_string())?;
    let Some(textures) = profile
        .properties
        .into_iter()
        .find(|property| property.name == "textures")
    else {
        return Ok(None);
    };
    let decoded = STANDARD
        .decode(textures.value.as_bytes())
        .map_err(|error| error.to_string())?;
    let payload: TexturesPayload =
        serde_json::from_slice(&decoded).map_err(|error| error.to_string())?;
    Ok(payload.textures.skin.map(|skin| Skin {
        slim: skin
            .metadata
            .and_then(|metadata| metadata.model)
            .is_some_and(|model| model == "slim"),
        url: skin.url,
    }))
}

#[cfg(test)]
mod tests {
    use super::translate;

    #[test]
    fn translates_known_yggdrasil_errors() {
        assert_eq!(
            translate(
                Some("ForbiddenOperationException"),
                Some("Invalid credentials. Invalid username or password.")
            ),
            "Identifiant ou mot de passe incorrect."
        );
        assert_eq!(
            translate(Some("ForbiddenOperationException"), Some("Custom")),
            "Custom"
        );
    }
}
