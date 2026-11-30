import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { useApp } from '../context/AppContext';
import { getLanguage, setLanguage, t } from '../lib/i18n';
import './settings.css';

interface LocalMod {
  name: string;
  size: number;
  managed: boolean;
}

interface SettingsData {
  installation_directory: string;
  local_mods: LocalMod[];
}

const LOCALES = [
  { code: 'fr', label: 'Français' },
  { code: 'en', label: 'English' },
];

function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function Settings() {
  const { config, updateConfig, refresh } = useApp();
  const [selectedLang, setSelectedLang] = useState(getLanguage());
  const [ramMb, setRamMb] = useState(config?.ram_mb ?? 4096);
  const [settingsData, setSettingsData] = useState<SettingsData | null>(null);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState('');
  const [error, setError] = useState('');
  const configuredRamMb = config?.ram_mb;
  const configuredLanguage = config?.language;
  const selectedInstance = config?.selected_instance;
  const selectedServer = config?.selected_server_id;
  const installationDirectory = config?.installation_dir;

  const loadSettings = useCallback(async () => {
    try {
      const data = await invoke<SettingsData>('get_settings_data');
      setSettingsData(data);
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  }, []);

  useEffect(() => {
    if (configuredRamMb === undefined) return;
    setRamMb(configuredRamMb);
    if (configuredLanguage && configuredLanguage !== getLanguage()) {
      setLanguage(configuredLanguage);
      setSelectedLang(getLanguage());
    }
  }, [configuredRamMb, configuredLanguage]);

  useEffect(() => {
    if (selectedInstance !== undefined) void loadSettings();
  }, [selectedInstance, selectedServer, installationDirectory, loadSettings]);

  useEffect(() => {
    const handleLanguageChange = () => setSelectedLang(getLanguage());
    window.addEventListener('languagechange', handleLanguageChange);
    return () => window.removeEventListener('languagechange', handleLanguageChange);
  }, []);

  const handleLanguageSelect = async (language: string) => {
    setLanguage(language);
    setSelectedLang(language);
    try {
      await updateConfig({ language });
      setStatus(t('ui.settings.saved'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  };

  const handleRamChange = (value: number) => {
    setRamMb(Math.max(2048, Math.min(16384, value)));
  };

  const saveRam = async () => {
    try {
      await updateConfig({ ram_mb: ramMb });
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  };

  const chooseInstallationDirectory = async () => {
    try {
      const selection = await open({
        directory: true,
        multiple: false,
        title: t('ui.settings.folder.choose'),
      });
      if (typeof selection !== 'string') return;
      setBusy(true);
      const directory = await invoke<string>('set_installation_directory', { directory: selection });
      await refresh();
      setSettingsData((current) => current ? { ...current, installation_directory: directory } : current);
      setStatus(t('ui.settings.folder.saved'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  const resetInstallationDirectory = async () => {
    try {
      setBusy(true);
      const directory = await invoke<string>('set_installation_directory', { directory: null });
      await refresh();
      setSettingsData((current) => current ? { ...current, installation_directory: directory } : current);
      setStatus(t('ui.settings.folder.reset'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  const addLocalMods = async () => {
    try {
      const selection = await open({
        multiple: true,
        title: t('ui.settings.mods.choose'),
        filters: [{ name: 'Minecraft mods', extensions: ['jar'] }],
      });
      if (!selection || typeof selection === 'string') return;
      setBusy(true);
      const mods = await invoke<LocalMod[]>('add_local_mods', { sourcePaths: selection });
      setSettingsData((current) => current ? { ...current, local_mods: mods } : current);
      setStatus(t('ui.settings.mods.added'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  const removeLocalMod = async (name: string) => {
    try {
      setBusy(true);
      const mods = await invoke<LocalMod[]>('remove_local_mod', { name });
      setSettingsData((current) => current ? { ...current, local_mods: mods } : current);
      setStatus(t('ui.settings.mods.removed'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div id="settings">
      <header className="settings-header">
        <p className="settings-eyebrow">{t('ui.settings.eyebrow')}</p>
        <h1>{t('ui.settings.general.title')}</h1>
        <p>{t('ui.settings.general.description')}</p>
      </header>

      <div className="settings-content">
        <section className="settings-group">
          <div className="settings-item">
            <div className="settings-heading">
              <div>
                <h2>{t('ui.settings.ram.title')}</h2>
                <p className="settings-description">{t('ui.settings.ram.description')}</p>
              </div>
              <span className="settings-value-badge">
                {ramMb % 1024 === 0 ? `${ramMb / 1024}` : (ramMb / 1024).toFixed(1)} GB
              </span>
            </div>
            <input
              type="range"
              id="ram-slider"
              min="2"
              max="16"
              step="1"
              value={Math.round(ramMb / 1024)}
              disabled={!config || busy}
              onChange={(event) => handleRamChange(Number(event.target.value) * 1024)}
              onPointerUp={() => { void saveRam(); }}
              onKeyUp={() => { void saveRam(); }}
              onBlur={() => { void saveRam(); }}
              aria-label={t('ui.settings.ram.title')}
            />
            <div className="range-labels"><span>2 GB</span><span>16 GB</span></div>
          </div>
        </section>

        <section className="settings-group">
          <div className="settings-item">
            <div className="settings-heading">
              <div>
                <h2>{t('ui.settings.folder.title')}</h2>
                <p className="settings-description">{t('ui.settings.folder.description')}</p>
              </div>
            </div>
            <div className="settings-path" title={settingsData?.installation_directory ?? ''}>
              {settingsData?.installation_directory ?? t('ui.settings.loading')}
            </div>
            <div className="settings-actions">
              <button type="button" className="settings-action-button" onClick={() => { void chooseInstallationDirectory(); }} disabled={busy || !config}>
                {t('ui.settings.folder.choose')}
              </button>
              {config?.installation_dir && (
                <button type="button" className="settings-secondary-button" onClick={() => { void resetInstallationDirectory(); }} disabled={busy}>
                  {t('ui.settings.folder.default')}
                </button>
              )}
            </div>
          </div>
        </section>

        <section className="settings-group">
          <div className="settings-item">
            <div className="settings-heading">
              <div>
                <h2>{t('ui.settings.lang.title')}</h2>
                <p className="settings-description">{t('ui.settings.lang.description')}</p>
              </div>
            </div>
            <select
              id="lang-select"
              className="settings-select"
              value={selectedLang}
              onChange={(event) => { void handleLanguageSelect(event.target.value); }}
              disabled={!config}
            >
              {LOCALES.map((locale) => <option key={locale.code} value={locale.code}>{locale.label}</option>)}
            </select>
          </div>
        </section>

        <section className="settings-group settings-mods-group">
          <div className="settings-item">
            <div className="settings-heading">
              <div>
                <h2>{t('ui.settings.mods.title')}</h2>
                <p className="settings-description">{t('ui.settings.mods.description')}</p>
              </div>
              <span className="settings-value-badge">{settingsData?.local_mods.length ?? 0}</span>
            </div>
            <button type="button" className="settings-action-button" onClick={() => { void addLocalMods(); }} disabled={busy || !settingsData}>
              {t('ui.settings.mods.add')}
            </button>
            <ul className="mods-list">
              {settingsData?.local_mods.map((mod) => (
                <li className="mod-row" key={mod.name}>
                  <div className="mod-details">
                    <span className="mod-name">{mod.name}</span>
                    <span className="mod-meta">
                      {formatSize(mod.size)} · {mod.managed ? t('ui.settings.mods.managed') : t('ui.settings.mods.local')}
                    </span>
                  </div>
                  {!mod.managed && (
                    <button
                      type="button"
                      className="mod-remove-button"
                      onClick={() => { void removeLocalMod(mod.name); }}
                      disabled={busy}
                      aria-label={t('ui.settings.mods.remove', { name: mod.name })}
                    >
                      {t('ui.settings.mods.removeShort')}
                    </button>
                  )}
                </li>
              ))}
              {settingsData && settingsData.local_mods.length === 0 && (
                <li className="mods-empty">{t('ui.settings.mods.empty')}</li>
              )}
            </ul>
          </div>
        </section>
      </div>

      {status && !error && <p className="settings-status" role="status">{status}</p>}
      {error && <p className="settings-error" role="alert">{error}</p>}
    </div>
  );
}
