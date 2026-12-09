// ============================================================================
//  Fichier généré par Claude (Anthropic), via Claude Code.
//  Créé dans le commit 5d46435 « feat(auth): add Heretic IDP login,
//  authenticated launch and server news » (30/11/2026).
//  Connexion par le site (lien heretic://) via Claude Code le 09/12/2026.
// ============================================================================

// Commandes Tauri de la page « Compte » : afficher l'état de connexion, se connecter
// en passant par le site, choisir un profil de jeu, se déconnecter et récupérer le skin du joueur.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
// Ouvre une URL dans le navigateur par défaut du système.
use tauri_plugin_opener::OpenerExt;

use crate::{
    auth::{
        AuthSession, AuthState, GameProfile, auth_server_url, http_client, save_session, site_url,
        web_login::{self, Callback, WebLoginState},
        yggdrasil,
    },
    storage::paths::AppPaths,
};

/// Nom de l'événement envoyé à l'interface quand la connexion par le site se termine.
const WEB_LOGIN_EVENT: &str = "web-login";

/// Vue de la session pour l'interface : le jeton d'accès n'est jamais exposé au webview.
/// (Le webview = la page web React ; on évite d'y faire transiter des secrets.)
#[derive(Clone, Serialize)]
pub struct AccountInfo {
    /// Serveur d'authentification utilisé (affiché pour information).
    server_url: String,
    /// Site Heretic IDP (inscription, gestion du compte), ouvert dans le navigateur.
    site_url: String,
    /// `true` si une session existe.
    logged_in: bool,
    /// Profil de jeu sélectionné, s'il y en a un.
    profile: Option<GameProfile>,
    /// Tous les profils du compte (pour la liste de choix).
    profiles: Vec<GameProfile>,
}

impl AccountInfo {
    /// Construit la vue à partir d'une session (ou de son absence).
    fn from_session(session: Option<&AuthSession>) -> Self {
        Self {
            server_url: auth_server_url(),
            site_url: site_url(),
            logged_in: session.is_some(),
            profile: session.and_then(|session| session.selected_profile.clone()),
            profiles: session
                .map(|session| session.available_profiles.clone())
                .unwrap_or_default(),
        }
    }
}

/// Renvoie l'état actuel du compte (appelé à l'ouverture de la page Compte).
#[tauri::command]
pub async fn get_account(auth: State<'_, AuthState>) -> Result<AccountInfo, String> {
    Ok(AccountInfo::from_session(auth.0.lock().await.as_ref()))
}

/// Étape 1 de la connexion par le site : prépare la demande et ouvre le navigateur
/// sur la page « Autoriser le launcher ». La suite arrive par le lien `heretic://`
/// (voir `handle_deep_link`), et l'interface est prévenue par l'événement `web-login`.
#[tauri::command]
pub fn start_web_login(app: AppHandle, web: State<'_, WebLoginState>) -> Result<(), String> {
    let url = web_login::start(&web, &site_url())?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| format!("Impossible d'ouvrir le navigateur : {error}"))
}

/// Abandonne la connexion par le site (bouton « Annuler » du launcher) :
/// un lien `heretic://` arrivé ensuite sera ignoré.
#[tauri::command]
pub fn cancel_web_login(web: State<'_, WebLoginState>) {
    web_login::cancel(&web);
}

/// Contenu de l'événement `web-login` : le compte connecté, ou un message d'erreur.
#[derive(Clone, Serialize)]
struct WebLoginEvent {
    account: Option<AccountInfo>,
    error: Option<String>,
}

/// Étape 3 : appelée pour chaque lien `heretic://…` reçu (voir `lib.rs`).
/// Les liens qui ne répondent pas à la demande en cours sont ignorés sans rien dire.
pub async fn handle_deep_link(app: AppHandle, url: url::Url) {
    let Some(callback) = web_login::parse_callback(&url) else {
        return;
    };
    let web = app.state::<WebLoginState>();
    let result = match callback {
        Callback::Denied { state } => {
            if web_login::take_verifier(&web, &state).is_none() {
                return;
            }
            Err("Connexion annulée sur le site.".to_owned())
        }
        Callback::Code { code, state } => {
            let Some(verifier) = web_login::take_verifier(&web, &state) else {
                return;
            };
            finish_web_login(&app, &code, &verifier).await
        }
    };

    // Ramène le launcher au premier plan : le joueur était dans son navigateur.
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let event = match result {
        Ok(account) => WebLoginEvent {
            account: Some(account),
            error: None,
        },
        Err(error) => WebLoginEvent {
            account: None,
            error: Some(error),
        },
    };
    if let Err(error) = app.emit(WEB_LOGIN_EVENT, event) {
        eprintln!("Impossible de prévenir l'interface de la connexion : {error}");
    }
}

/// Échange le code contre une session, puis l'enregistre (disque + mémoire).
async fn finish_web_login(
    app: &AppHandle,
    code: &str,
    verifier: &str,
) -> Result<AccountInfo, String> {
    let client = http_client()?;
    let session =
        yggdrasil::exchange_launcher_code(&client, &auth_server_url(), &site_url(), code, verifier)
            .await?;

    let auth = app.state::<AuthState>();
    let paths = app.state::<AppPaths>();
    let mut guard = auth.0.lock().await;
    // S'il y avait déjà une session, on révoque son jeton côté serveur pour ne pas le laisser traîner.
    if let Some(previous) = guard.take() {
        yggdrasil::invalidate(&client, &previous).await;
    }
    // Sauvegarde sur disque (pour rester connecté au prochain démarrage) puis en mémoire.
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
    // Le profil demandé est déjà celui sélectionné : rien à faire.
    if session
        .selected_profile
        .as_ref()
        .is_some_and(|profile| profile.id == profile_id)
    {
        return Ok(AccountInfo::from_session(Some(&session)));
    }
    // Un autre profil est déjà lié : le protocole Yggdrasil interdit d'en changer
    // sans obtenir un nouveau jeton (donc se reconnecter).
    if session.selected_profile.is_some() {
        return Err("Déconnecte-toi puis reconnecte-toi pour changer de profil.".into());
    }
    // Vérifie que le profil fait bien partie de ceux du compte.
    let profile = session
        .available_profiles
        .iter()
        .find(|profile| profile.id == profile_id)
        .cloned()
        .ok_or("Profil inconnu.")?;

    // Un « refresh » avec `selectedProfile` lie le profil au jeton.
    let client = http_client()?;
    let refreshed = yggdrasil::refresh(&client, &session, Some(&profile)).await?;
    save_session(&paths, Some(&refreshed))?;
    let info = AccountInfo::from_session(Some(&refreshed));
    *guard = Some(refreshed);
    Ok(info)
}

/// Déconnexion : révoque le jeton côté serveur (si possible) et efface la session locale.
#[tauri::command]
pub async fn logout(
    auth: State<'_, AuthState>,
    paths: State<'_, AppPaths>,
) -> Result<AccountInfo, String> {
    let mut guard = auth.0.lock().await;
    // `take()` retire la session de l'état (le laisse à `None`) et nous la donne.
    if let Some(session) = guard.take() {
        if let Ok(client) = http_client() {
            yggdrasil::invalidate(&client, &session).await;
        }
    }
    // Écrit `null` dans auth.json.
    save_session(&paths, None)?;
    Ok(AccountInfo::from_session(None))
}

/// Skin envoyé à l'interface pour l'afficher en 3D.
#[derive(Serialize)]
pub struct AccountSkin {
    /// PNG en data URL : évite les restrictions CORS du rendu WebGL.
    /// (Une « data URL » contient l'image elle-même encodée en Base64 : `data:image/png;base64,...`.)
    data_url: String,
    /// Modèle à bras fins (« Alex ») ou classique (« Steve »).
    slim: bool,
}

/// Taille maximale acceptée pour un skin (2 Mo) : protège contre un fichier énorme.
const MAX_SKIN_BYTES: usize = 2 * 1024 * 1024;

/// Récupère le skin du profil sélectionné. `Ok(None)` = pas de skin à afficher.
#[tauri::command]
pub async fn get_account_skin(auth: State<'_, AuthState>) -> Result<Option<AccountSkin>, String> {
    // On copie juste ce qu'il faut dans un bloc séparé : le verrou est relâché
    // à la fin du bloc, avant les requêtes réseau, pour ne pas bloquer les autres commandes.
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
    // Demande au sessionserver l'URL du skin.
    let Some(skin) = yggdrasil::fetch_skin(&client, &server_url, &profile_id).await? else {
        return Ok(None);
    };
    // Sécurité : on ne télécharge que des URLs web classiques (pas de `file://`, etc.).
    let url = reqwest::Url::parse(&skin.url).map_err(|error| error.to_string())?;
    if !matches!(url.scheme(), "http" | "https") {
        return Ok(None);
    }
    // Télécharge l'image.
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
    // Rejette les fichiers trop gros ou qui ne commencent pas par la « signature » PNG
    // (les 8 octets magiques présents au début de tout fichier PNG).
    if bytes.len() > MAX_SKIN_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Ok(None);
    }
    Ok(Some(AccountSkin {
        data_url: format!("data:image/png;base64,{}", STANDARD.encode(&bytes)),
        slim: skin.slim,
    }))
}
