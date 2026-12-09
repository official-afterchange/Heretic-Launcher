// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Refonte au style de Heretic IDP via Claude Code le 09/12/2026.
//  Connexion par le site (à la place du formulaire) via Claude Code le 09/12/2026.
// ============================================================================

// Page « Compte » (route /account), au style des pages compte du site Heretic IDP.
// Trois affichages possibles :
//   1. compte pas encore chargé → seulement l'en-tête ;
//   2. déconnecté → joueur éteint sous son halo + bouton « Se connecter avec le site » (<WebLogin>) ;
//      le mot de passe se tape sur le site, jamais dans le launcher ;
//   3. connecté → joueur en 3D sous son halo à gauche ; à droite le profil actif,
//      son UUID, la liste des profils du compte et les boutons gérer / se déconnecter.

import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
// `listen` reçoit les événements envoyés par le backend Rust (`app.emit(...)`).
import { listen } from '@tauri-apps/api/event';
// Ouvre une URL dans le navigateur par défaut du système (plugin Tauri « opener »).
import { openUrl } from '@tauri-apps/plugin-opener';
import { useApp, type Account as AccountInfo, type WebLoginEvent } from '../context/AppContext';
import { t } from '../lib/i18n';
import { useAccountSkin } from '../hooks/useAccountSkin';
import SkinViewer from '../components/skinviewer';
import './account.css';

/**
 * Ouvre l'espace compte du site Heretic IDP dans le navigateur.
 * @param view vue de la page compte (`register` = inscription), sinon la page d'accueil du compte
 */
function openAccountPage(siteUrl: string, view?: string) {
  void openUrl(`${siteUrl}/account${view ? `#/${view}` : ''}`).catch((error: unknown) => {
    console.error('Impossible d’ouvrir l’espace compte :', error);
  });
}

/**
 * Connexion par le site (panneau de la quatrième colonne) :
 * le bouton ouvre le navigateur sur la page « Autoriser le launcher » ; après l'accord du joueur,
 * le site renvoie un lien heretic:// au launcher, et le backend émet l'événement « web-login ».
 * Le compte connecté est enregistré par AppContext (qui écoute aussi cet événement) : ce composant
 * ne gère que l'attente et les erreurs.
 * @param siteUrl site Heretic IDP (affiché sous le bouton, et pour l'inscription)
 */
function WebLogin({ siteUrl }: { siteUrl: string }) {
  /** true entre l'ouverture du navigateur et le retour du site. */
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Fin de la connexion : on sort de l'attente, et on affiche l'erreur s'il y en a une.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    listen<WebLoginEvent>('web-login', ({ payload }) => {
      setWaiting(false);
      setError(payload.error);
    }).then((stop) => {
      // `listen` est asynchrone : si la page a déjà été quittée, on se désabonne tout de suite.
      if (cancelled) stop();
      else unlisten = stop;
    }).catch((listenError: unknown) => console.error('Impossible d’écouter la connexion :', listenError));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  /** Ouvre le navigateur sur le site (le backend prépare la demande et ses secrets). */
  const start = async () => {
    setError(null);
    try {
      await invoke('start_web_login');
      setWaiting(true);
    } catch (startError) {
      setError(String(startError));
    }
  };

  /** Abandonne l'attente : un retour du site arrivant après sera ignoré par le backend. */
  const cancel = () => {
    setWaiting(false);
    void invoke('cancel_web_login');
  };

  return (
    <section className="panel login-panel" aria-labelledby="account-login-title">
      <h2 id="account-login-title">{t('ui.account.login.title')}</h2>
      <p className="hint">{t(waiting ? 'ui.account.login.waiting' : 'ui.account.login.description')}</p>

      {/* Erreur éventuelle ; role="alert" la fait annoncer par les lecteurs d'écran. */}
      {error && <p className="msg error" role="alert">{error}</p>}

      {waiting ? (
        <div className="login-actions">
          {/* Le navigateur a pu être fermé par erreur : on peut le rouvrir (nouvelle demande). */}
          <button className="submit" type="button" onClick={() => { void start(); }}>
            {t('ui.account.login.reopen')}
          </button>
          <button className="secondary" type="button" onClick={cancel}>
            {t('ui.account.login.cancel')}
          </button>
        </div>
      ) : (
        <button className="submit" type="button" onClick={() => { void start(); }}>
          {t('ui.account.login.submit')}
        </button>
      )}

      {/* Pas encore de compte : lien vers l'inscription sur le site. */}
      <p className="switch">
        <button type="button" className="link" onClick={() => openAccountPage(siteUrl, 'register')}>
          {t('ui.account.login.register')}
        </button>
      </p>
      <p className="server-hint">{t('ui.account.login.server', { url: siteUrl })}</p>
    </section>
  );
}

export default function Account() {
  const { account, setAccount } = useApp();
  /** Skin du profil actif (null = skin par défaut), partagé avec la barre du haut et l'accueil. */
  const skin = useAccountSkin();
  /** true pendant une action (choix de profil, déconnexion). */
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  /** Exécute une commande Rust qui renvoie l'état du compte, et met à jour l'état global. */
  const run = async (command: string, args?: Record<string, unknown>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      setAccount(await invoke<AccountInfo>(command, args));
    } catch (commandError) {
      setError(String(commandError));
    } finally {
      setBusy(false);
    }
  };

  // En-tête commun aux trois affichages : grand titre en Didone, texte d'appui dans la quatrième colonne.
  const header = (
    <header className="masthead">
      <h1 className="title">{t('ui.account.title')}</h1>
      <div className="masthead-side">
        <p className="small-caps">{t('ui.account.eyebrow')}</p>
        <p>{t('ui.account.description')}</p>
      </div>
    </header>
  );

  // 1) Compte pas encore chargé.
  if (!account) return <div id="account">{header}</div>;

  // 2) Déconnecté : joueur éteint à gauche, formulaire de connexion à droite.
  if (!account.logged_in) {
    return (
      <div id="account">
        {header}
        <div className="account-stage">
          <div className="account-figure">
            <SkinViewer muted />
          </div>
          <WebLogin siteUrl={account.site_url} />
        </div>
      </div>
    );
  }

  // 3) Connecté.
  const active = account.profile;
  // Aucun profil choisi alors qu'il en existe : le joueur doit en sélectionner un.
  const needsChoice = !active && account.profiles.length > 0;

  return (
    <div id="account">
      {header}

      {/* Titre de section, comme « Mon profil » sur le tableau de bord de l'IDP. */}
      <div className="section-head">
        <h2>{t('ui.account.list.title')}</h2>
        <span className="small-caps">{t('ui.account.list.count', { count: account.profiles.length })}</span>
      </div>

      <section className="profile" aria-labelledby="account-details-title">
        {/* ===== Gauche : le joueur en 3D sous son halo ===== */}
        <div className="account-figure">
          <SkinViewer skin={skin} muted={!active} />
          <p className="caption">{t('ui.account.skin.overview')}</p>
        </div>

        {/* ===== Droite : profil actif, UUID, liste des profils, actions ===== */}
        <div className="profile-body">
          <p className="small-caps eyebrow">{t('ui.account.details.eyebrow')}</p>
          <h2 id="account-details-title">{active?.name ?? t('ui.account.details.none')}</h2>
          {active && <span className="badge ok">{t('ui.account.list.active')}</span>}
          {/* UUID du profil (utile pour le support / les admins du serveur). */}
          {active && <p className="uuid" title={t('ui.account.details.uuid')}>{active.id}</p>}

          {needsChoice && <p className="hint">{t('ui.account.list.pick')}</p>}

          {/* Liste des profils : une ligne par profil, séparées par des filets. */}
          <ul className="profiles">
            {account.profiles.map((profile) => {
              const isActive = profile.id === active?.id;
              return (
                <li key={profile.id}>
                  {/* Un clic lie ce profil au jeton. Une fois un profil choisi, les autres sont
                      désactivés : le protocole impose de se reconnecter pour en changer. */}
                  <button
                    className={`profile-row${isActive ? ' is-active' : ''}`}
                    onClick={() => { if (!isActive) void run('select_profile', { profileId: profile.id }); }}
                    disabled={busy || (!!active && !isActive)}
                    type="button"
                    aria-pressed={isActive}
                  >
                    <span className="profile-name">{profile.name}</span>
                    <span className="small-caps">
                      {isActive ? t('ui.account.list.active') : needsChoice ? t('ui.account.list.choose') : ''}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
          <p className="muted note">
            {account.profiles.length === 0 ? t('ui.account.list.empty') : t('ui.account.list.note')}
          </p>

          {error && <p className="msg error" role="alert">{error}</p>}
          <div className="row actions">
            <button type="button" className="secondary" onClick={() => openAccountPage(account.site_url)}>
              {t('ui.account.details.manage')}
            </button>
            <button type="button" onClick={() => void run('logout')} disabled={busy}>
              {t('ui.account.details.logout')}
            </button>
          </div>
        </div>
      </section>
    </div>
  );
}
