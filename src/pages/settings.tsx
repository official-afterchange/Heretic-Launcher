// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Refonte au style de Heretic IDP via Claude Code le 09/12/2026.
// ============================================================================

// Page « Paramètres » (route /settings) :
// - mémoire vive allouée au jeu (curseur 2 à 16 Go) ;
// - dossier d'installation des données de jeu ;
// - langue de l'interface ;
// - mods locaux (ajout / suppression de fichiers .jar, à côté des mods du modpack).

import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
// Boîte de dialogue native « Ouvrir » (choix de dossier ou de fichiers).
import { open } from '@tauri-apps/plugin-dialog';
import { useApp } from '../context/AppContext';
import { getLanguage, setLanguage, t } from '../lib/i18n';
import './settings.css';

/** Un mod du dossier mods/ (miroir de `LocalModInfo` côté Rust). */
interface LocalMod {
  name: string;
  size: number;
  /** true = mod du modpack, non supprimable ici. */
  managed: boolean;
}

/** Réponse de la commande `get_settings_data`. */
interface SettingsData {
  installation_directory: string;
  local_mods: LocalMod[];
}

/** Langues proposées dans la liste déroulante (un fichier `locales/<code>.json` doit exister). */
const LOCALES = [
  { code: 'fr', label: 'Français' },
  { code: 'en', label: 'English' },
];

/** Taille lisible : « 512 KB » sous 1 Mo, sinon « 3.4 MB ». */
function formatSize(bytes: number): string {
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export default function Settings() {
  const { config, updateConfig, refresh } = useApp();
  // --- État local de la page ---
  const [selectedLang, setSelectedLang] = useState(getLanguage());
  /** Valeur du curseur de RAM (en Mo), sauvegardée au relâchement. */
  const [ramMb, setRamMb] = useState(config?.ram_mb ?? 4096);
  const [settingsData, setSettingsData] = useState<SettingsData | null>(null);
  /** true pendant une opération (boutons désactivés). */
  const [busy, setBusy] = useState(false);
  /** Message de succès. */
  const [status, setStatus] = useState('');
  /** Message d'erreur (prioritaire sur le message de succès). */
  const [error, setError] = useState('');
  // Valeurs extraites de la config, utilisées comme dépendances des effets ci-dessous.
  const configuredRamMb = config?.ram_mb;
  const configuredLanguage = config?.language;
  const selectedInstance = config?.selected_instance;
  const selectedServer = config?.selected_server_id;
  const installationDirectory = config?.installation_dir;

  /** Récupère le dossier d'installation et la liste des mods auprès du backend. */
  const loadSettings = useCallback(async () => {
    try {
      const data = await invoke<SettingsData>('get_settings_data');
      setSettingsData(data);
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  }, []);

  // Quand la config arrive (ou change), synchronise le curseur de RAM et la langue.
  useEffect(() => {
    if (configuredRamMb === undefined) return;
    setRamMb(configuredRamMb);
    if (configuredLanguage && configuredLanguage !== getLanguage()) {
      setLanguage(configuredLanguage);
      setSelectedLang(getLanguage());
    }
  }, [configuredRamMb, configuredLanguage]);

  // Recharge les données quand l'instance, le serveur ou le dossier d'installation change.
  useEffect(() => {
    if (selectedInstance !== undefined) void loadSettings();
  }, [selectedInstance, selectedServer, installationDirectory, loadSettings]);

  // Suit les changements de langue faits ailleurs (événement émis par le module i18n).
  useEffect(() => {
    const handleLanguageChange = () => setSelectedLang(getLanguage());
    window.addEventListener('languagechange', handleLanguageChange);
    return () => window.removeEventListener('languagechange', handleLanguageChange);
  }, []);

  /** Nouvelle langue choisie : appliquée tout de suite puis sauvegardée dans la config. */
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

  /** Pendant le déplacement du curseur : borne la valeur entre 2 Go et 16 Go (sans sauvegarder). */
  const handleRamChange = (value: number) => {
    setRamMb(Math.max(2048, Math.min(16384, value)));
  };

  /** Sauvegarde la RAM (appelé au relâchement de la souris, d'une touche, ou à la perte du focus). */
  const saveRam = async () => {
    try {
      await updateConfig({ ram_mb: ramMb });
      setError('');
    } catch (reason) {
      setError(String(reason));
    }
  };

  /** Ouvre un sélecteur de dossier puis demande au backend de déplacer les données. */
  const chooseInstallationDirectory = async () => {
    try {
      const selection = await open({
        directory: true,
        multiple: false,
        title: t('ui.settings.folder.choose'),
      });
      // Annulé par l'utilisateur (null) → rien à faire.
      if (typeof selection !== 'string') return;
      setBusy(true);
      const directory = await invoke<string>('set_installation_directory', { directory: selection });
      await refresh();
      // Met à jour seulement le chemin affiché, en gardant la liste des mods.
      setSettingsData((current) => current ? { ...current, installation_directory: directory } : current);
      setStatus(t('ui.settings.folder.saved'));
      setError('');
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  /** Revient au dossier d'installation par défaut (`directory: null`). */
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

  /** Ouvre un sélecteur de fichiers .jar et les copie dans le dossier mods/. */
  const addLocalMods = async () => {
    try {
      const selection = await open({
        multiple: true,
        title: t('ui.settings.mods.choose'),
        filters: [{ name: 'Minecraft mods', extensions: ['jar'] }],
      });
      // Annulé, ou résultat inattendu (texte seul alors qu'on demande une liste).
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

  /** Supprime un mod local ; le backend renvoie la liste mise à jour. */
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
      {/* En-tête : grand titre en Didone, texte d'appui dans la quatrième colonne. */}
      <header className="masthead">
        <h1 className="title">{t('ui.settings.general.title')}</h1>
        <div className="masthead-side">
          <p className="small-caps">{t('ui.settings.eyebrow')}</p>
          <p>{t('ui.settings.general.description')}</p>
        </div>
      </header>

      {/* Réglages sur deux colonnes, chacune occupant deux des quatre colonnes de la page. */}
      <div className="settings">
        {/* ===== Mémoire vive ===== */}
        <section>
          <h2>{t('ui.settings.ram.title')}</h2>
          {/* Valeur en très grand (Didone) : « 4 Go » pour une valeur ronde, sinon « 4.5 Go ». */}
          <p className="ram-value">
            {ramMb % 1024 === 0 ? `${ramMb / 1024}` : (ramMb / 1024).toFixed(1)}<span> GB</span>
          </p>
          {/* Le curseur travaille en Go (2 à 16), la config en Mo : d'où les × / ÷ 1024. */}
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
          <div className="range-labels small-caps"><span>2 GB</span><span>16 GB</span></div>
          <p className="muted">{t('ui.settings.ram.description')}</p>
        </section>

        {/* ===== Langue ===== */}
        <section>
          <h2>{t('ui.settings.lang.title')}</h2>
          <label>
            {t('ui.settings.lang.description')}
            <select
              id="lang-select"
              value={selectedLang}
              onChange={(event) => { void handleLanguageSelect(event.target.value); }}
              disabled={!config}
            >
              {LOCALES.map((locale) => <option key={locale.code} value={locale.code}>{locale.label}</option>)}
            </select>
          </label>
        </section>

        {/* ===== Dossier d'installation ===== */}
        <section>
          <h2>{t('ui.settings.folder.title')}</h2>
          {/* Chemin actuel ; l'infobulle (title) montre le chemin complet s'il est tronqué. */}
          <p className="settings-path" title={settingsData?.installation_directory ?? ''}>
            {settingsData?.installation_directory ?? t('ui.settings.loading')}
          </p>
          <div className="row">
            <button type="button" onClick={() => { void chooseInstallationDirectory(); }} disabled={busy || !config}>
              {t('ui.settings.folder.choose')}
            </button>
            {/* « Dossier par défaut » n'apparaît que si un dossier personnalisé est défini. */}
            {config?.installation_dir && (
              <button type="button" className="secondary" onClick={() => { void resetInstallationDirectory(); }} disabled={busy}>
                {t('ui.settings.folder.default')}
              </button>
            )}
          </div>
          <p className="muted">{t('ui.settings.folder.description')}</p>
        </section>

        {/* ===== Mods ===== */}
        <section className="mods">
          <h2>
            {t('ui.settings.mods.title')}
            <span className="small-caps count">{settingsData?.local_mods.length ?? 0}</span>
          </h2>
          <button type="button" onClick={() => { void addLocalMods(); }} disabled={busy || !settingsData}>
            {t('ui.settings.mods.add')}
          </button>
          <p className="muted">{t('ui.settings.mods.description')}</p>
          <ul className="mods-list">
            {settingsData?.local_mods.map((mod) => (
              <li className="mod-row" key={mod.name}>
                <div className="mod-details">
                  <span className="mod-name">{mod.name}</span>
                  <span className="mod-meta">
                    {formatSize(mod.size)} · {mod.managed ? t('ui.settings.mods.managed') : t('ui.settings.mods.local')}
                  </span>
                </div>
                {/* Bouton « Retirer » seulement pour les mods ajoutés par le joueur. */}
                {!mod.managed && (
                  <button
                    type="button"
                    className="link"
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
              <li className="mods-empty muted">{t('ui.settings.mods.empty')}</li>
            )}
          </ul>
        </section>
      </div>

      {/* Messages en bas de page : succès (seulement s'il n'y a pas d'erreur) ou erreur. */}
      {status && !error && <p className="msg ok settings-msg" role="status">{status}</p>}
      {error && <p className="msg error settings-msg" role="alert">{error}</p>}
    </div>
  );
}
