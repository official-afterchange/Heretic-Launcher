import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { t } from '../lib/i18n';
import { useServerStatus } from '../hooks/useServerStatus';
import './home.css';
import { useApp, type PackServer } from '../context/AppContext';

type LaunchProgress = {
  step: string;
  message: string;
};

function serverAddress(server: PackServer) {
  const address = server.address ?? server.ip;
  if (!address) return null;
  const port = server.port ?? 25565;
  if (address.startsWith('[')) {
    const suffix = address.split(']').slice(1).join(']');
    return /^:\d+$/.test(suffix) ? address : `${address}:${port}`;
  }
  const colonCount = (address.match(/:/g) ?? []).length;
  if (colonCount > 1) return `[${address}]:${port}`;
  if (colonCount === 1 && /^.+:\d+$/.test(address)) return address;
  return `${address}:${port}`;
}

export default function Home() {
  const { instance, config, manifest, manifestError, updateConfig, refresh } = useApp();
  const servers = manifest?.modpack.servers ?? [];
  const selectedServer = servers.find((server) => server.id === config?.selected_server_id) ?? servers[0];
  const selectedServerAddress = (selectedServer && serverAddress(selectedServer))
    ?? manifest?.modpack.server_address
    ?? instance?.server_address;
  const selectedMinecraftVersion = selectedServer?.minecraft?.version
    ?? manifest?.modpack.minecraft?.version
    ?? instance?.minecraft_version;
  const { status, loading } = useServerStatus(selectedServerAddress);
  const [preparing, setPreparing] = useState(false);
  const [gameRunning, setGameRunning] = useState(false);
  const [preparationMessage, setPreparationMessage] = useState('');

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    listen<LaunchProgress>('launch-progress', ({ payload }) => {
      setPreparationMessage(payload.message);
      if (payload.step === 'started') setGameRunning(true);
      if (payload.step === 'stopped' || payload.step === 'error') setGameRunning(false);
    }).then((stopListening) => {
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

  const handlePlayClick = async () => {
    if (preparing || gameRunning || !manifest) return;

    setPreparing(true);
    setPreparationMessage(t('ui.home.download.starting'));
    try {
      const username = config?.player_username.trim() ?? '';
      if (!username) throw new Error(t('ui.home.download.usernameRequired'));
      await invoke('launch_instance', { serverId: selectedServer?.id ?? null });
      setPreparationMessage(t('ui.home.download.started'));
      setGameRunning(true);
    } catch (error) {
      console.error('Échec de la préparation de Minecraft :', error);
      setPreparationMessage(`${t('ui.home.download.error')} ${String(error)}`);
    } finally {
      setPreparing(false);
    }
  };

  const handleServerChange = async (serverId: string) => {
    try {
      await updateConfig({ selected_server_id: serverId });
      await refresh();
    } catch (error) {
      setPreparationMessage(String(error));
    }
  };

  return (
    <div id="home">
      <div className="home-grid">
        <div className="hero-section">
          <div id="statut"><span className="status-dot"></span>
          {loading ? (
            <p>searching</p>
          ) : status?.online ? (
            <p>online</p>
          ) : (
            <p>offline</p>
          )}
          </div>

          <div className="main-content">
            <div className="logo-container">
              <img src="./assets/img/logo.png" alt={manifest?.modpack.name ?? 'Modpack'} />
            </div>

            <div className="play-controls">
              {servers.length > 0 && (
                <label className="server-select-wrap">
                  <span>{t('ui.home.chooseServer')}</span>
                  <select
                    className="server-select"
                    value={selectedServer?.id ?? ''}
                    onChange={(event) => { void handleServerChange(event.target.value); }}
                    disabled={preparing || gameRunning}
                    aria-label={t('ui.home.chooseServer')}
                  >
                    {servers.map((server) => (
                      <option key={server.id} value={server.id}>
                        {server.name || server.id}{(server.address ?? server.ip)
                          ? ` · ${serverAddress(server)}`
                          : ''}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <button className="play-button" onClick={handlePlayClick} disabled={preparing || gameRunning || !manifest}>
                <img src="./assets/img/play.png" alt="" />
                <b>
                  <p>{preparing ? t('ui.home.download.preparing') : gameRunning ? t('ui.home.download.running') : t('ui.home.play')}</p>
                </b>
              </button>
            </div>
            {preparationMessage && (
              <div className={`download-status${preparing ? ' is-active' : ''}`} role="status" aria-live="polite">
                {preparing && <span className="download-spinner" aria-hidden="true" />}
                <span>{preparationMessage}</span>
              </div>
            )}
          </div>

          <p id="message">
            {manifest
              ? `${manifest.modpack.name} ${manifest.modpack.version}${selectedMinecraftVersion ? ` · Minecraft ${selectedMinecraftVersion}` : ''}`
              : manifestError ?? t('ui.home.download.preparing')}
          </p>
        </div>

        <div className="sidebar-section">
          <div className="info-card news-card">
            <h3>{t('ui.home.news')}</h3>
            <div className="news-items">
              {/* Contenu dynamique des news */}
            </div>
          </div>

          <div className="info-card server-info-card">
            <h3>{t('ui.home.server')}</h3>
            
            {loading ? (
              <div className="server-stats">
                <p className="stat-label">Chargement...</p>
              </div>
            ) : status?.online ? (
              <div className="server-stats">
                <div className="stat">
                  <span className="stat-label">{t('ui.home.players')} {t('status.online')}</span>
                  <span className="stat-value" id="count-players">{status.players_online} / {status.players_max}</span>
                </div>
                <div className="stat">
                  <span className="stat-label">{t('ui.home.ping')} {t('status.average')}</span>
                  <span className="stat-value" id="ping-value">{status.ping_ms}ms</span>
                </div>
              </div>
            ) : (
              <div className="server-stats">
                <p className="stat-label">Hors Ligne</p>
              </div>
            )}
            <div className="quick-actions">
              <a href="#" className="mini-btn"><img src="./assets/img/discord.png" alt="" /> Discord</a>
              <a href="#" className="mini-btn"><img src="./assets/img/internet.png" alt="" /> Site Web</a>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}