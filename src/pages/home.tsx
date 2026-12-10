// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Refonte au style de Heretic IDP via Claude Code le 09/12/2026.
//  Port par défaut (25565) masqué dans l'adresse affichée via Claude Code le 10/12/2026.
// ============================================================================

// Page d'accueil (route /) : le joueur en 3D sous son halo et le nom du modpack en grand,
// statut et choix du serveur, bouton « Jouer », progression de l'installation/lancement,
// puis le serveur sélectionné (joueurs, latence) et ses actualités.

import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
// `listen` permet de recevoir les événements envoyés par le backend Rust (`app.emit(...)`).
import { listen } from '@tauri-apps/api/event';
import { t } from '../lib/i18n';
import { useServerStatus } from '../hooks/useServerStatus';
import { useAccountSkin } from '../hooks/useAccountSkin';
import SkinViewer from '../components/skinviewer';
import './home.css';
import { useApp, type PackServer } from '../context/AppContext';

/** Contenu de l'événement « launch-progress » (structure `Progress` côté Rust). */
type LaunchProgress = {
  step: string;
  message: string;
};

/** Actualité normalisée, prête à être affichée. */
type NewsEntry = {
  title?: string;
  body?: string;
  date?: string;
  url?: string;
};

/** Convertit une valeur inconnue en texte affichable (texte ou nombre), sinon `undefined`. */
function displayText(value: unknown): string | undefined {
  return typeof value === 'string' || typeof value === 'number' ? String(value) : undefined;
}

/**
 * Le format des news dans le manifest est libre. Cette fonction accepte plusieurs formes
 * et les ramène toutes à une liste de `NewsEntry` :
 * - un tableau d'objets ou de textes ;
 * - un objet contenant le tableau dans `items`, `articles`, `news` ou `data` ;
 * - un objet unique, ou un simple texte.
 */
function newsEntries(value: unknown): NewsEntry[] {
  // Étape 1 : obtenir un tableau d'éléments bruts.
  const records = Array.isArray(value)
    ? value
    : value && typeof value === 'object'
      ? (() => {
          const container = value as Record<string, unknown>;
          // `??` prend la première valeur qui n'est ni null ni undefined.
          const nested = container.items ?? container.articles ?? container.news ?? container.data;
          return Array.isArray(nested) ? nested : [value];
        })()
      : value == null ? [] : [value];

  // Étape 2 : convertir chaque élément ; `flatMap` permet d'en ignorer certains (tableau vide).
  return records.flatMap((record): NewsEntry[] => {
    // Simple texte → corps de la news.
    if (typeof record === 'string' || typeof record === 'number') {
      return [{ body: String(record) }];
    }
    if (!record || typeof record !== 'object') return [];

    // Objet : on accepte plusieurs noms de champs possibles pour chaque information.
    const item = record as Record<string, unknown>;
    const title = displayText(item.title ?? item.name);
    const body = displayText(item.content ?? item.body ?? item.description ?? item.text ?? item.message);
    const date = displayText(item.date ?? item.published_at ?? item.publishedAt ?? item.created_at);
    const url = displayText(item.url ?? item.link);
    // Une news sans titre ni contenu est ignorée.
    return title || body ? [{ title, body, date, url }] : [];
  });
}

/**
 * Adresse « hôte:port » d'un serveur du manifest (même logique que `server_address` côté Rust) :
 * ajoute le port par défaut si besoin et met les IPv6 entre crochets.
 */
function serverAddress(server: PackServer) {
  const address = server.address ?? server.ip;
  if (!address) return null;
  const port = server.port ?? 25565;
  // IPv6 déjà entre crochets : garde le port s'il est présent.
  if (address.startsWith('[')) {
    const suffix = address.split(']').slice(1).join(']');
    return /^:\d+$/.test(suffix) ? address : `${address}:${port}`;
  }
  const colonCount = (address.match(/:/g) ?? []).length;
  // IPv6 brute → crochets.
  if (colonCount > 1) return `[${address}]:${port}`;
  // Déjà « hôte:port ».
  if (colonCount === 1 && /^.+:\d+$/.test(address)) return address;
  return `${address}:${port}`;
}

/**
 * Adresse telle qu'on l'affiche au joueur : sans « :25565 », le port par défaut de Minecraft,
 * que le jeu ajoute de lui-même (« play.exemple.fr:25565 » → « play.exemple.fr »).
 * Un autre port reste affiché, car il faut le taper dans Minecraft.
 * Seul l'affichage change : le statut du serveur est toujours demandé avec l'adresse complète.
 */
function displayAddress(address: string) {
  return address.replace(/:25565$/, '');
}

export default function Home() {
  const { instance, config, account, manifest, manifestError, updateConfig, refresh, refreshAccount } = useApp();
  // --- Valeurs dérivées du manifest et de la config ---
  const servers = manifest?.modpack.servers ?? [];
  // Serveur sélectionné : celui de la config, sinon le premier.
  const selectedServer = servers.find((server) => server.id === config?.selected_server_id) ?? servers[0];
  // News du serveur, sinon news globales du manifest, sinon celles du modpack.
  const news = newsEntries(selectedServer?.news ?? manifest?.news ?? manifest?.modpack.news);
  const selectedServerAddress = (selectedServer && serverAddress(selectedServer))
    ?? manifest?.modpack.server_address
    ?? instance?.server_address;
  const selectedMinecraftVersion = selectedServer?.minecraft?.version
    ?? manifest?.modpack.minecraft?.version
    ?? instance?.minecraft_version;
  // Statut du serveur, rafraîchi toutes les 30 s.
  const { status, loading } = useServerStatus(selectedServerAddress);
  // Skin du joueur connecté, affiché sous le halo.
  const skin = useAccountSkin();
  // --- État local de la page ---
  /** true pendant l'installation / le lancement. */
  const [preparing, setPreparing] = useState(false);
  /** true tant que Minecraft est ouvert. */
  const [gameRunning, setGameRunning] = useState(false);
  /** Dernier message de progression à afficher. */
  const [preparationMessage, setPreparationMessage] = useState('');

  // Écoute les messages de progression envoyés par le backend pendant le lancement.
  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<LaunchProgress>('launch-progress', ({ payload }) => {
      setPreparationMessage(payload.message);
      if (payload.step === 'started') setGameRunning(true);
      if (payload.step === 'stopped' || payload.step === 'error') setGameRunning(false);
    }).then((stopListening) => {
      // `listen` est asynchrone : si la page a déjà été quittée entre-temps, on se désabonne tout de suite.
      if (cancelled) stopListening();
      else unlisten = stopListening;
    }).catch((error: unknown) => {
      console.error('Impossible d’écouter la progression du téléchargement :', error);
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  /** Clic sur « Jouer » : demande au backend d'installer puis de lancer le jeu. */
  const handlePlayClick = async () => {
    if (preparing || gameRunning || !manifest) return;

    setPreparing(true);
    setPreparationMessage(t('ui.home.download.starting'));
    try {
      // Vérification côté interface : un profil de jeu est requis.
      if (!account?.profile) throw new Error(t('ui.home.download.loginRequired'));
      // Le backend renvoie dès que le jeu a démarré (il n'attend pas sa fermeture).
      await invoke('launch_instance', { serverId: selectedServer?.id ?? null });
      setPreparationMessage(t('ui.home.download.started'));
      setGameRunning(true);
    } catch (error) {
      console.error('Échec de la préparation de Minecraft :', error);
      setPreparationMessage(`${t('ui.home.download.error')} ${String(error)}`);
      // Une session expirée est effacée côté backend : on resynchronise l'affichage.
      void refreshAccount();
    } finally {
      setPreparing(false);
    }
  };

  /** Changement de serveur dans la liste déroulante : sauvegarde puis recharge le manifest/l'instance. */
  const handleServerChange = async (serverId: string) => {
    try {
      await updateConfig({ selected_server_id: serverId });
      await refresh();
    } catch (error) {
      setPreparationMessage(String(error));
    }
  };

  // Texte et classe de la pastille de statut du serveur.
  const statusKey = loading ? 'searching' : status?.online ? 'online' : 'offline';
  const statusText = loading ? t('ui.home.searching') : status?.online ? t('status.online') : t('status.offline');
  // Nom affiché en grand sous le halo : celui du modpack, sinon celui du launcher.
  const title = manifest?.modpack.name ?? t('app.name');

  return (
    <div id="home">
      {/* ===== Scène principale, comme le haut de la page d'accueil de l'IDP :
          le joueur sous son halo sur trois colonnes, le panneau de jeu sur la quatrième ===== */}
      <div className="stage">
        <div className="hero">
          {/* Joueur éteint tant que personne n'est connecté. */}
          <SkinViewer skin={skin} muted={!account?.profile} />
          <h1 className="title">{title}</h1>
        </div>

        <section className="panel" aria-label={t('ui.home.server')}>
          {/* Statut du serveur (recherche / en ligne / hors ligne), en petites capitales. */}
          <p className={`server-status small-caps is-${statusKey}`}>
            <span className="status-dot" aria-hidden="true" />{statusText}
          </p>

          {/* Ligne d'info : « Modpack 1.0.0 · Minecraft 1.21 », ou l'erreur de chargement du manifest. */}
          <p className="lede" id="message">
            {manifest ? (
              <>
                <strong>{manifest.modpack.name} {manifest.modpack.version}</strong>
                {selectedMinecraftVersion ? ` · Minecraft ${selectedMinecraftVersion}` : ''}
              </>
            ) : manifestError ?? t('ui.home.loading')}
          </p>

          {/* Liste des serveurs, affichée seulement s'il y en a ; bloquée pendant un lancement. */}
          {servers.length > 0 && (
            <label className="field">
              {t('ui.home.chooseServer')}
              <select
                value={selectedServer?.id ?? ''}
                onChange={(event) => { void handleServerChange(event.target.value); }}
                disabled={preparing || gameRunning}
              >
                {servers.map((server) => (
                  <option key={server.id} value={server.id}>{server.name || server.id}</option>
                ))}
              </select>
            </label>
          )}

          {/* Adresse du serveur, en police à chasse fixe et sélectionnable d'un clic. */}
          {selectedServerAddress && (
            <div className="address">
              <p className="small-caps">{t('ui.home.address')}</p>
              <code>{displayAddress(selectedServerAddress)}</code>
            </div>
          )}

          {/* Bouton « Jouer » : texte selon l'état (préparation / en cours / jouer). */}
          <button className="play-button" onClick={handlePlayClick} disabled={preparing || gameRunning || !manifest}>
            {preparing ? t('ui.home.download.preparing') : gameRunning ? t('ui.home.download.running') : t('ui.home.play')}
          </button>

          {/* Message de progression avec un trait qui défile pendant la préparation.
              `aria-live` fait lire le message par les lecteurs d'écran quand il change. */}
          {preparationMessage && (
            <div className={`download-status${preparing ? ' is-active' : ''}`} role="status" aria-live="polite">
              {preparing && <span className="download-bar" aria-hidden="true" />}
              <span>{preparationMessage}</span>
            </div>
          )}
        </section>
      </div>

      {/* ===== Le serveur et ses actualités, comme la section « Rejoindre » de l'IDP ===== */}
      <section className="join">
        <div className="section-head">
          <h2>{t('ui.home.server')}</h2>
          <span className="small-caps">{selectedServer?.name ?? ''}</span>
        </div>

        <div className="join-grid">
          {/* Gauche : nombre de joueurs connectés en très grand, puis la latence. */}
          <div className="server-summary">
            <p className="small-caps">{t('ui.home.players')}</p>
            {loading ? (
              <p className="muted">{t('ui.home.loading')}</p>
            ) : status?.online ? (
              <>
                <p className="online">
                  <span className="count" id="count-players">{status.players_online}</span>
                  / {status.players_max} {t('ui.home.playersOnline')}
                </p>
                <p className="small-caps">{t('ui.home.latency')}</p>
                <p className="ping" id="ping-value">{status.ping_ms} ms</p>
              </>
            ) : (
              <p className="muted">{t('status.offline')}</p>
            )}
          </div>

          {/* Droite : les actualités, séparées par des filets. */}
          <div className="news">
            <p className="small-caps">{t('ui.home.news')}</p>
            {news.length > 0 ? (
              <ul>
                {news.map((item, index) => (
                  <li className="news-item" key={`${item.date ?? 'news'}-${item.title ?? index}`}>
                    {item.date && <time className="news-date small-caps">{item.date}</time>}
                    {item.title && <h3>{item.title}</h3>}
                    {item.body && <p>{item.body}</p>}
                    {item.url && <a className="news-link" href={item.url} target="_blank" rel="noreferrer">{item.url}</a>}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="muted">{t('ui.home.newsEmpty')}</p>
            )}
          </div>
        </div>
      </section>
    </div>
  );
}
