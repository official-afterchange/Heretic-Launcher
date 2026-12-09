// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Refonte au style de Heretic IDP via Claude Code le 09/12/2026.
// ============================================================================

// Mise en page commune à toutes les pages, au style du site Heretic IDP :
// - barre du haut en quatre colonnes (joueur, pages, réglages, boutons réduire/agrandir/fermer) ;
// - zone centrale où s'affiche la page active (<Outlet />) ;
// - pied de page (version, mention légale, réseaux sociaux).
// La fenêtre Tauri n'a pas de barre de titre système : ce composant la remplace.

import { useState, useEffect, type CSSProperties } from 'react';
import { Outlet, Link, useLocation } from 'react-router-dom';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { t } from './lib/i18n';
import { useApp } from './context/AppContext';
import { DEFAULT_SKIN, useAccountSkin } from './hooks/useAccountSkin';
import './styles.css'

export default function layout() {
  // URL actuelle : sert à surligner l'icône de la page active.
  const location = useLocation();
  const { account } = useApp();
  // Skin du profil actif, pour le visage 2D de la barre du haut.
  const skin = useAccountSkin();
  // Objet « fenêtre » Tauri (null si on n'est pas dans l'appli).
  const [appWindow, setAppWindow] = useState<ReturnType<typeof getCurrentWindow> | null>(null);
  const [isMaximized, setIsMaximized] = useState<boolean>(false);

  // Au montage : récupère la fenêtre et suit son état agrandi/normal.
  useEffect(() => {
    // Hors de Tauri (navigateur classique), ces API n'existent pas.
    if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
      return;
    }

    const win = getCurrentWindow();
    setAppWindow(win);

    win.isMaximized().then((maximized) => {
      setIsMaximized(maximized);
    });

    // Fonction de désinscription renvoyée par `onResized` (connue de façon asynchrone).
    let unlistenFn: (() => void) | undefined;

    // À chaque redimensionnement, on vérifie si la fenêtre est agrandie.
    win.onResized(async () => {
      const maximized = await win.isMaximized();
      setIsMaximized(maximized);
    }).then((fn) => {
      unlistenFn = fn;
    });

    // Nettoyage : on arrête d'écouter les redimensionnements.
    return () => {
      if (unlistenFn) unlistenFn();
    };
  }, []);

  // --- Actions des trois boutons de la barre du haut ---

  const minimizeWindow = async () => {
    if (!appWindow) return;
    try {
      await appWindow.minimize();
    } catch (error) {
      console.error('Impossible de minimiser la fenêtre :', error);
    }
  };

  const toggleFullScreen = async () => {
    if (!appWindow) return;
    try {
      await appWindow.toggleMaximize();
      setIsMaximized(await appWindow.isMaximized());
    } catch (error) {
      console.error('Impossible de maximiser la fenêtre :', error);
    }
  };

  const fermerFenetre = async () => {
    if (!appWindow) return;
    try {
      await appWindow.close();
    } catch (error) {
      console.error('Impossible de fermer la fenêtre :', error);
    }
  };


  /** Attribut aria-current="page" sur le lien de la page affichée (le CSS le met en blanc). */
  const current = (path: string) => (location.pathname === path ? 'page' as const : undefined);

  // Skin affiché dans le visage 2D : celui du joueur, sinon le skin par défaut.
  const faceSkin = `url("${skin?.src ?? DEFAULT_SKIN}")`;

  return (
    // La classe « maximized » permet au CSS de retirer les coins arrondis en plein écran.
    <div id="window" className={isMaximized ? 'maximized' : ''}>
      {/* ===== Barre du haut, comme la navigation de l'IDP : un groupe de liens par colonne =====
          data-tauri-drag-region : on peut déplacer la fenêtre en attrapant ces zones vides
          (Tauri ne réagit que sur l'élément qui porte l'attribut, pas sur les liens qu'il contient). */}
      <header className="topnav" data-tauri-drag-region>
        {/* Colonne 1 : le logo (l'éclipse) et le nom du serveur, comme la « marque » en haut à gauche de l'IDP.
            L'image ignore la souris (CSS) : on attrape la fenêtre à travers elle pour la déplacer. */}
        <div className="navcol" data-tauri-drag-region>
          <span className="mark" data-tauri-drag-region>
            <img className="symbol" src="/assets/img/symbol.svg" alt="" draggable={false} />
            Heretic
          </span>
        </div>

        {/* Colonne 2 : pages principales. */}
        <nav className="navcol" aria-label={t('nav.label')} data-tauri-drag-region>
          <Link to="/" aria-current={current('/')}>{t('nav.home')}</Link>
          <Link to="/info" aria-current={current('/info')}>{t('nav.info')}</Link>
          <Link to="/browser" aria-current={current('/browser')}>{t('nav.browser')}</Link>
        </nav>

        {/* Colonne 3 : réglages. */}
        <div className="navcol" data-tauri-drag-region>
          <Link to="/settings" aria-current={current('/settings')}>{t('nav.settings')}</Link>
        </div>

        {/* Colonne 4 : le joueur, puis réduire / agrandir / fermer dessinés en traits fins (SVG). */}
        <div className="navcol window-controls" data-tauri-drag-region>
          {/* Visage et pseudo du joueur (ou « Invité »), lien vers la page Compte. */}
          <Link to="/account" className="player" aria-current={current('/account')}>
            {/* La variable CSS --skin donne la texture au visage (voir .face2d dans styles.css). */}
            <span className="face2d" style={{ '--skin': faceSkin } as CSSProperties} aria-hidden="true">
              <span className="hat" />
            </span>
            <span className="name" id="layout-username">{account?.profile?.name ?? t('ui.account.guest')}</span>
          </Link>
          <button type="button" onClick={minimizeWindow} aria-label={t('window.minimize')}>
            <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M1 6h10" stroke="currentColor" /></svg>
          </button>
          <button type="button" onClick={toggleFullScreen} aria-label={t('window.maximize')}>
            <svg viewBox="0 0 12 12" aria-hidden="true"><rect x="1.5" y="1.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
          </button>
          <button type="button" className="close" onClick={fermerFenetre} aria-label={t('window.close')}>
            <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M1.5 1.5l9 9M10.5 1.5l-9 9" stroke="currentColor" /></svg>
          </button>
        </div>
      </header>

      <main id="view-port">
        {/* C'est ici que React Router affichera la vue active (Home, Settings, Info, etc.) */}
        <Outlet />
      </main>

      {/* ===== Pied de page : version et mention légale à gauche, réseaux sociaux à droite ===== */}
      <footer id="footer">
        <p className="legal">{t('ui.info.version.value')} · {t('footer.not_affiliated')} · {t('footer.copyright')}</p>
        {/* Liens ouverts dans le navigateur par défaut du système. */}
        <p className="social">
          <a href="https://discord.gg" target="_blank" rel="noreferrer">Discord</a>
          <a href="https://youtube.com" target="_blank" rel="noreferrer">YouTube</a>
          <a href="https://x.com" target="_blank" rel="noreferrer">X</a>
          <a href="https://tiktok.com" target="_blank" rel="noreferrer">TikTok</a>
          <a href="https://google.com" target="_blank" rel="noreferrer">{t('nav.website')}</a>
        </p>
      </footer>
    </div>
  );
}
