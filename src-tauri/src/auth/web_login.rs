// ============================================================================
//  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
// ============================================================================

//! Connexion au compte Heretic en passant par le site (le mot de passe n'est jamais tapé
//! dans le launcher). Déroulé :
//!
//! 1. Le launcher tire au sort deux secrets : `state` et `verifier` (gardés en mémoire).
//!    Il ouvre le navigateur sur `<site>/account#/launcher?state=…&challenge=…`, où
//!    `challenge = BASE64URL(SHA-256(verifier))` (méthode « PKCE », RFC 7636).
//! 2. Le joueur se connecte sur le site et clique sur « Autoriser ». Le site obtient un code
//!    à usage unique (valable 2 minutes) et ouvre le lien `heretic://auth?code=…&state=…`.
//! 3. Windows transmet ce lien au launcher (plugin « deep-link »). Le launcher vérifie que
//!    `state` est bien le sien (sinon un site tiers pourrait le connecter à SON compte), puis
//!    échange le code + le `verifier` contre une session (`yggdrasil::exchange_launcher_code`).
//!
//! Pourquoi PKCE : n'importe quel programme peut s'enregistrer pour les liens `heretic://`.
//! S'il attrape le code, il ne peut rien en faire sans le `verifier`, resté dans ce launcher.

use std::{sync::Mutex, time::Duration, time::Instant};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

/// Schéma des liens de retour (déclaré dans `tauri.conf.json`, section `plugins.deep-link`).
pub const SCHEME: &str = "heretic";

/// Durée pendant laquelle le launcher attend le retour du site. Au-delà, la demande est oubliée.
const PENDING_TTL: Duration = Duration::from_secs(10 * 60);

/// Une demande de connexion en cours (étape 1 → étape 3).
pub struct PendingWebLogin {
    /// Valeur aléatoire renvoyée telle quelle par le site : prouve que le lien répond à NOTRE demande.
    state: String,
    /// Secret PKCE, envoyé seulement au moment d'échanger le code.
    verifier: String,
    /// Moment de la demande (pour l'expiration).
    created: Instant,
}

/// État partagé : au plus une demande en cours. Un `std::sync::Mutex` suffit, car il n'est
/// jamais gardé pendant une requête réseau.
#[derive(Default)]
pub struct WebLoginState(pub Mutex<Option<PendingWebLogin>>);

/// Ce que contient un lien `heretic://auth?…` reçu du site.
#[derive(Debug, PartialEq, Eq)]
pub enum Callback {
    /// Le joueur a autorisé le launcher.
    Code { code: String, state: String },
    /// Le joueur a annulé (ou le site a renvoyé une erreur).
    Denied { state: String },
}

/// `n` octets aléatoires (générateur du système), encodés en Base64 « URL » sans `=`.
/// 32 octets → 43 caractères, la taille minimale d'un `verifier` PKCE.
fn random_token(n: usize) -> Result<String, String> {
    let mut bytes = vec![0u8; n];
    getrandom::fill(&mut bytes)
        .map_err(|error| format!("Générateur aléatoire indisponible : {error}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

/// Calcule le `challenge` PKCE d'un `verifier` : BASE64URL(SHA-256(verifier)), sans `=`.
pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Étape 1 : crée une nouvelle demande (elle remplace une éventuelle demande précédente)
/// et renvoie l'adresse de la page du site à ouvrir dans le navigateur.
pub fn start(state: &WebLoginState, site_url: &str) -> Result<String, String> {
    let pending = PendingWebLogin {
        state: random_token(24)?,
        verifier: random_token(32)?,
        created: Instant::now(),
    };
    // Les deux valeurs n'utilisent que [A-Za-z0-9_-] : inutile de les encoder dans l'URL.
    let url = format!(
        "{site_url}/account#/launcher?state={}&challenge={}",
        pending.state,
        challenge_for(&pending.verifier)
    );
    *state.0.lock().map_err(|error| error.to_string())? = Some(pending);
    Ok(url)
}

/// Abandonne la demande en cours (bouton « Annuler » du launcher).
pub fn cancel(state: &WebLoginState) {
    if let Ok(mut guard) = state.0.lock() {
        *guard = None;
    }
}

/// Étape 3 : si `returned_state` correspond à la demande en cours (et qu'elle n'a pas expiré),
/// la retire (usage unique) et renvoie son `verifier`. Sinon `None` : le lien est ignoré.
pub fn take_verifier(state: &WebLoginState, returned_state: &str) -> Option<String> {
    let mut guard = state.0.lock().ok()?;
    let matches = guard.as_ref().is_some_and(|pending| {
        pending.state == returned_state && pending.created.elapsed() < PENDING_TTL
    });
    // `take()` vide la demande : un même lien ne peut pas servir deux fois.
    if matches {
        guard.take().map(|pending| pending.verifier)
    } else {
        None
    }
}

/// Analyse un lien reçu par le launcher. `None` si ce n'est pas un lien de connexion valide
/// (autre schéma, autre « hôte » que `auth`, paramètres manquants).
pub fn parse_callback(url: &url::Url) -> Option<Callback> {
    if url.scheme() != SCHEME || url.host_str() != Some("auth") {
        return None;
    }
    // Lit un paramètre de la partie « ?a=1&b=2 » de l'URL.
    let param = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
            .filter(|value| !value.is_empty())
    };
    let state = param("state")?;
    if param("error").is_some() {
        return Some(Callback::Denied { state });
    }
    Some(Callback::Code {
        code: param("code")?,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exemple officiel de la RFC 7636 (annexe B) : le site calcule la même valeur en PHP.
    #[test]
    fn challenge_matches_rfc_example() {
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn start_builds_the_site_url_and_keeps_the_secrets() {
        let state = WebLoginState::default();
        let url = start(&state, "https://auth.example").unwrap();
        assert!(url.starts_with("https://auth.example/account#/launcher?state="));

        let guard = state.0.lock().unwrap();
        let pending = guard.as_ref().unwrap();
        // 32 octets en Base64 sans `=` → 43 caractères, comme l'exige PKCE.
        assert_eq!(pending.verifier.len(), 43);
        assert!(url.ends_with(&format!("&challenge={}", challenge_for(&pending.verifier))));
    }

    #[test]
    fn verifier_is_given_once_and_only_for_the_right_state() {
        let state = WebLoginState::default();
        start(&state, "https://auth.example").unwrap();
        let expected = state.0.lock().unwrap().as_ref().unwrap().state.clone();

        assert_eq!(take_verifier(&state, "autre-state"), None);
        assert!(take_verifier(&state, &expected).is_some());
        // Déjà utilisé.
        assert_eq!(take_verifier(&state, &expected), None);
    }

    #[test]
    fn parses_callbacks() {
        let parse = |s: &str| parse_callback(&url::Url::parse(s).unwrap());
        assert_eq!(
            parse("heretic://auth?code=abc&state=xyz"),
            Some(Callback::Code {
                code: "abc".into(),
                state: "xyz".into()
            })
        );
        assert_eq!(
            parse("heretic://auth?error=access_denied&state=xyz"),
            Some(Callback::Denied {
                state: "xyz".into()
            })
        );
        // Sans state, autre hôte ou autre schéma : ignoré.
        assert_eq!(parse("heretic://auth?code=abc"), None);
        assert_eq!(parse("heretic://autre?code=abc&state=xyz"), None);
        assert_eq!(parse("https://auth?code=abc&state=xyz"), None);
    }
}
