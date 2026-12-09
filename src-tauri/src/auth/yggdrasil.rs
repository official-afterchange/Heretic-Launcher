// ============================================================================
//  Fichier généré par Claude (Anthropic), via Claude Code.
//  Créé dans le commit 5d46435 « feat(auth): add Heretic IDP login,
//  authenticated launch and server news » (30/11/2026).
//  Connexion par le site (code à usage unique) ajoutée via Claude Code le 09/12/2026.
// ============================================================================

//! Client minimal de l'API Yggdrasil (authserver / sessionserver).
//!
//! Yggdrasil est le protocole d'authentification historique de Mojang. Heretic IDP
//! l'implémente, ce qui permet à Minecraft (via authlib-injector) de s'y connecter.
//! Endpoints utilisés :
//! - `POST /api/launcher/token`      : code reçu du site + vérificateur PKCE → jeton d'accès
//!   (route propre à Heretic IDP, voir `web_login.rs` ; le mot de passe ne passe jamais par le launcher)
//! - `POST /authserver/refresh`      : renouvelle un jeton (et peut lier un profil)
//! - `POST /authserver/validate`     : le jeton est-il encore valide ?
//! - `POST /authserver/invalidate`   : révoque le jeton (déconnexion)
//! - `GET  /sessionserver/session/minecraft/profile/<id>` : infos publiques du profil (skin)

use std::fmt;

// Décodeur Base64 : les textures (skin) du profil sont envoyées encodées en Base64.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
// Macro `json!` pour écrire du JSON directement dans le code Rust.
use serde_json::json;

use super::{AuthSession, GameProfile};

/// Les deux familles d'erreurs possibles. La distinction est importante :
/// `Rejected` = la session est mauvaise (il faut se reconnecter),
/// `Unavailable` = problème temporaire (inutile d'effacer la session).
#[derive(Debug)]
pub enum YggdrasilError {
    /// Le serveur a refusé la requête (identifiants, jeton ou profil invalides).
    Rejected(String),
    /// Serveur injoignable ou réponse inattendue.
    Unavailable(String),
}

/// Permet d'afficher l'erreur (et donc d'appeler `.to_string()`) : on affiche simplement le message.
impl fmt::Display for YggdrasilError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rejected(message) | Self::Unavailable(message) => f.write_str(message),
        }
    }
}

/// Conversion automatique en `String` : permet d'utiliser `?` dans les fonctions
/// qui renvoient `Result<_, String>` (comme les commandes Tauri).
impl From<YggdrasilError> for String {
    fn from(error: YggdrasilError) -> Self {
        error.to_string()
    }
}

/// Corps JSON d'une réponse d'erreur Yggdrasil, ex. :
/// `{ "error": "ForbiddenOperationException", "errorMessage": "Invalid token." }`
/// `rename_all = "camelCase"` fait correspondre `error_message` (Rust) à `errorMessage` (JSON).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorBody {
    error: Option<String>,
    error_message: Option<String>,
}

/// Réponse commune à `/api/launcher/token` (même format qu'`authenticate`) et `refresh`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthResponse {
    access_token: String,
    client_token: String,
    /// Absent de la réponse à `refresh` → on garde alors la liste précédente.
    #[serde(default)]
    available_profiles: Option<Vec<GameProfile>>,
    #[serde(default)]
    selected_profile: Option<GameProfile>,
}

/// Transforme une erreur réseau de `reqwest` en `YggdrasilError::Unavailable`.
fn unavailable(error: reqwest::Error) -> YggdrasilError {
    YggdrasilError::Unavailable(format!("Serveur d'authentification injoignable : {error}"))
}

/// Traduit en français les messages d'erreur (en anglais) renvoyés par le serveur.
/// `error` = type technique de l'erreur, `message` = texte lisible.
/// Les cas sont testés dans l'ordre : le premier qui correspond gagne.
fn translate(error: Option<&str>, message: Option<&str>) -> String {
    match (error, message) {
        // `_` = « peu importe la valeur de ce champ ».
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
        // Code du site expiré (2 minutes), déjà utilisé, ou ne correspondant pas à ce launcher.
        (_, Some("Invalid or expired launcher code.")) => {
            "La connexion a expiré. Recommence depuis le launcher.".into()
        }
        (Some("TooManyRequests"), _) => {
            "Trop de tentatives de connexion. Réessaie dans quelques minutes.".into()
        }
        // Message inconnu mais non vide : on l'affiche tel quel.
        (_, Some(message)) if !message.is_empty() => message.to_owned(),
        // Pas de message : on affiche au moins le type d'erreur.
        (Some(error), _) => error.to_owned(),
        // Rien du tout : message générique.
        _ => "Requête refusée par le serveur d'authentification.".into(),
    }
}

/// Envoie une requête POST avec un corps JSON et classe le résultat :
/// - code 2xx → `Ok(réponse)`
/// - code 4xx (erreur du client : mauvais identifiants, jeton invalide…) → `Rejected`
/// - code 5xx ou réseau en panne → `Unavailable`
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
    // Essaie de lire le message d'erreur JSON ; `.ok()` → `None` si le corps n'est pas du JSON.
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

/// Échange le code à usage unique reçu du site (lien `heretic://auth?code=…`) contre une session.
/// `code_verifier` est le secret PKCE que seul ce launcher connaît : sans lui, un code
/// intercepté en chemin ne sert à rien. Voir `web_login.rs` pour le déroulé complet.
///
/// - `server_url` : racine de l'API Yggdrasil (enregistrée dans la session) ;
/// - `site_url`   : racine du site Heretic IDP, où se trouve `/api/launcher/token`.
pub async fn exchange_launcher_code(
    client: &reqwest::Client,
    server_url: &str,
    site_url: &str,
    code: &str,
    code_verifier: &str,
) -> Result<AuthSession, YggdrasilError> {
    let response: AuthResponse = post(
        client,
        format!("{site_url}/api/launcher/token"),
        json!({
            "code": code,
            "codeVerifier": code_verifier,
            // Pas de `clientToken` : le serveur en génère un et le renvoie.
        }),
    )
    // Premier `?` : erreur HTTP ; `.json()` : lit la réponse ; second `?` : JSON invalide.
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
    // Si on veut choisir un profil, on l'ajoute au corps de la requête.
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
        // Le serveur renvoie un NOUVEL access token ; l'ancien n'est plus valable.
        access_token: response.access_token,
        client_token: response.client_token,
        // Si la réponse ne précise pas le profil/la liste, on reprend ceux de l'ancienne session.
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
        // Le serveur répond « 204 No Content » quand le jeton est valide.
        Ok(_) => Ok(true),
        // Refusé = jeton expiré/invalide → l'appelant tentera un `refresh`.
        Err(YggdrasilError::Rejected(_)) => Ok(false),
        // Serveur injoignable : on remonte l'erreur.
        Err(error) => Err(error.to_string()),
    }
}

/// Révoque le jeton côté serveur (au mieux : les erreurs sont ignorées).
pub async fn invalidate(client: &reqwest::Client, session: &AuthSession) {
    // `let _ =` ignore volontairement le résultat : même si le serveur est injoignable,
    // la déconnexion locale doit réussir.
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
/// (Elles contiennent notamment la clé publique qui sert à vérifier les signatures des skins.)
pub async fn fetch_metadata(client: &reqwest::Client, server_url: &str) -> Result<String, String> {
    let body = client
        .get(format!("{server_url}/"))
        .send()
        .await
        .map_err(|error| format!("Serveur d'authentification injoignable : {error}"))?
        // Transforme un code HTTP d'erreur (4xx/5xx) en `Err`.
        .error_for_status()
        .map_err(|error| format!("Métadonnées Yggdrasil indisponibles : {error}"))?
        .text()
        .await
        .map_err(|error| error.to_string())?;
    // On vérifie seulement que c'est du JSON valide (le résultat du parsing est jeté),
    // puis on renvoie le texte brut, sans le modifier.
    serde_json::from_str::<serde_json::Value>(&body)
        .map_err(|error| format!("Métadonnées Yggdrasil invalides : {error}"))?;
    Ok(body)
}

/// Skin d'un joueur : URL de l'image PNG et modèle de bras (`slim` = bras fins « Alex »).
pub struct Skin {
    pub url: String,
    pub slim: bool,
}

// --- Structures qui décrivent la réponse du sessionserver ---
// Réponse : { "id": "...", "name": "...", "properties": [ { "name": "textures", "value": "<base64>" } ] }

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

// Contenu de la propriété « textures » une fois décodée du Base64 :
// { "textures": { "SKIN": { "url": "...", "metadata": { "model": "slim" } } } }

#[derive(Deserialize)]
struct TexturesPayload {
    #[serde(default)]
    textures: Textures,
}

#[derive(Default, Deserialize)]
struct Textures {
    /// Le champ s'appelle « SKIN » en majuscules dans le JSON.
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
    // Sécurité : l'identifiant est inséré dans l'URL, on n'accepte donc que des caractères
    // hexadécimaux et des tirets (format UUID) pour empêcher toute injection de chemin.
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
    // 204 = profil introuvable : pas de skin.
    if response.status() == reqwest::StatusCode::NO_CONTENT {
        return Ok(None);
    }
    let profile: SessionProfile = response.json().await.map_err(|error| error.to_string())?;
    // Cherche la propriété « textures » ; `let ... else` sort de la fonction si elle est absente.
    let Some(textures) = profile
        .properties
        .into_iter()
        .find(|property| property.name == "textures")
    else {
        return Ok(None);
    };
    // Décode le Base64 puis le JSON qu'il contient.
    let decoded = STANDARD
        .decode(textures.value.as_bytes())
        .map_err(|error| error.to_string())?;
    let payload: TexturesPayload =
        serde_json::from_slice(&decoded).map_err(|error| error.to_string())?;
    Ok(payload.textures.skin.map(|skin| Skin {
        // `slim` vaut true uniquement si metadata.model == "slim" ; sinon modèle classique « Steve ».
        slim: skin
            .metadata
            .and_then(|metadata| metadata.model)
            .is_some_and(|model| model == "slim"),
        url: skin.url,
    }))
}

// Tests unitaires : compilés et exécutés seulement avec `cargo test`.
#[cfg(test)]
mod tests {
    use super::translate;

    /// Vérifie qu'un message connu est traduit et qu'un message inconnu est renvoyé tel quel.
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
