import { FormEvent, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useApp, type Account as AccountInfo } from '../context/AppContext';
import { t } from '../lib/i18n';
import SkinViewer, { type SkinSource } from '../components/skinviewer';
import './account.css';

type AccountSkin = {
  data_url: string;
  slim: boolean;
};

function openAccountPage(serverUrl: string) {
  void openUrl(`${serverUrl}/account`).catch((error: unknown) => {
    console.error('Impossible d’ouvrir l’espace compte :', error);
  });
}

function LoginForm({ serverUrl, onLoggedIn }: { serverUrl: string; onLoggedIn: (account: AccountInfo) => void }) {
  const [identifier, setIdentifier] = useState('');
  const [password, setPassword] = useState('');
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    if (pending) return;
    setPending(true);
    setError(null);
    try {
      const account = await invoke<AccountInfo>('login', { login: identifier.trim(), password });
      setPassword('');
      onLoggedIn(account);
    } catch (loginError) {
      setError(String(loginError));
    } finally {
      setPending(false);
    }
  };

  return (
    <section className="account-details account-login" aria-labelledby="account-login-title">
      <div className="account-details-heading">
        <div>
          <span className="account-eyebrow">{t('ui.account.login.eyebrow')}</span>
          <h2 id="account-login-title">{t('ui.account.login.title')}</h2>
        </div>
      </div>

      <form className="account-form" onSubmit={submit}>
        <div className="form-intro">
          <p>{t('ui.account.login.description')}</p>
        </div>
        <div className="form-group">
          <label htmlFor="login-identifier">{t('ui.account.login.identifier')}</label>
          <input
            className="account-input"
            id="login-identifier"
            type="text"
            autoComplete="username"
            placeholder={t('ui.account.login.identifierPlaceholder')}
            value={identifier}
            onChange={(event) => setIdentifier(event.target.value)}
            required
          />
        </div>
        <div className="form-group">
          <label htmlFor="login-password">{t('ui.account.login.password')}</label>
          <input
            className="account-input"
            id="login-password"
            type="password"
            autoComplete="current-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            required
          />
        </div>
        {error && <p className="account-error" role="alert">{error}</p>}
        <div className="account-save-row">
          <div className="account-links">
            <button type="button" className="link-button" onClick={() => openAccountPage(serverUrl)}>
              {t('ui.account.login.register')}
            </button>
            <button type="button" className="link-button" onClick={() => openAccountPage(serverUrl)}>
              {t('ui.account.login.forgot')}
            </button>
          </div>
          <button className="action-button" type="submit" disabled={pending}>
            {t(pending ? 'ui.account.login.pending' : 'ui.account.login.submit')}
            <span aria-hidden="true">→</span>
          </button>
        </div>
        <span className="input-hint">{t('ui.account.login.server', { url: serverUrl })}</span>
      </form>
    </section>
  );
}

export default function Account() {
  const { account, setAccount } = useApp();
  const [skin, setSkin] = useState<SkinSource | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const profileId = account?.profile?.id ?? null;

  useEffect(() => {
    setSkin(null);
    if (!profileId) return;
    let cancelled = false;
    invoke<AccountSkin | null>('get_account_skin')
      .then((result) => {
        if (!cancelled && result) setSkin({ src: result.data_url, slim: result.slim });
      })
      .catch((skinError: unknown) => console.error('Impossible de récupérer le skin :', skinError));
    return () => {
      cancelled = true;
    };
  }, [profileId]);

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

  const header = (
    <header className="account-header">
      <div>
        <span className="account-eyebrow">{t('ui.account.eyebrow')}</span>
        <h1>{t('ui.account.title')}</h1>
        <p>{t('ui.account.description')}</p>
      </div>
    </header>
  );

  if (!account) return <div id="account">{header}</div>;

  if (!account.logged_in) {
    return (
      <div id="account">
        {header}
        <div className="account-layout account-layout--single">
          <LoginForm serverUrl={account.server_url} onLoggedIn={(next) => { setError(null); setAccount(next); }} />
        </div>
      </div>
    );
  }

  const active = account.profile;
  const needsChoice = !active && account.profiles.length > 0;

  return (
    <div id="account">
      {header}

      <div className="account-layout">
        <aside className="account-list-panel">
          <div className="account-list-heading">
            <div>
              <h2>{t('ui.account.list.title')}</h2>
              <p>{t('ui.account.list.count', { count: account.profiles.length })}</p>
            </div>
            <span className="account-count">{account.profiles.length}</span>
          </div>

          {needsChoice && <p className="account-list-note account-list-note--top">{t('ui.account.list.pick')}</p>}

          <div className="account-list">
            {account.profiles.map((profile) => {
              const isActive = profile.id === active?.id;
              return (
                <button
                  className={`account-item${isActive ? ' is-active' : ''}`}
                  key={profile.id}
                  onClick={() => { if (!isActive) void run('select_profile', { profileId: profile.id }); }}
                  disabled={busy || (!!active && !isActive)}
                  type="button"
                  aria-pressed={isActive}
                >
                  <span className="account-avatar">{profile.name.charAt(0).toUpperCase()}</span>
                  <span className="account-item-copy">
                    <span className="account-item-name">{profile.name}</span>
                    <span className="account-item-type">
                      {isActive ? t('ui.account.details.online') : needsChoice ? t('ui.account.list.choose') : ''}
                    </span>
                  </span>
                  {isActive && <span className="account-active-dot" aria-label={t('ui.account.list.active')} />}
                </button>
              );
            })}
          </div>

          <p className="account-list-note">
            {account.profiles.length === 0 ? t('ui.account.list.empty') : t('ui.account.list.note')}
          </p>
        </aside>

        <section className="account-details" aria-labelledby="account-details-title">
          <div className="account-details-heading">
            <div>
              <span className="account-eyebrow">{t('ui.account.details.eyebrow')}</span>
              <h2 id="account-details-title">{active?.name ?? t('ui.account.details.none')}</h2>
            </div>
            {active && <span className="active-account-badge"><span />{t('ui.account.list.active')}</span>}
          </div>

          <div className="account-profile-content">
            <div className="skin-preview">
              <SkinViewer skin={skin} />
              <p>{t('ui.account.skin.overview')}</p>
            </div>

            <div className="account-form">
              {active && (
                <div className="form-group">
                  <label>{t('ui.account.details.uuid')}</label>
                  <code className="account-uuid">{active.id}</code>
                </div>
              )}
              {error && <p className="account-error" role="alert">{error}</p>}
              <div className="account-save-row">
                <button type="button" className="link-button" onClick={() => openAccountPage(account.server_url)}>
                  {t('ui.account.details.manage')}
                </button>
                <button className="action-button" onClick={() => void run('logout')} disabled={busy} type="button">
                  {t('ui.account.details.logout')}
                  <span aria-hidden="true">→</span>
                </button>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
