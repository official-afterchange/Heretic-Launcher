// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Composant racine : définit les « routes », c'est-à-dire quelle page afficher selon l'URL.

import { lazy, Suspense } from 'react';
import { BrowserRouter, Routes, Route } from 'react-router-dom';

import Layout from './layout';

// Chargement « paresseux » (lazy) : le code de chaque page n'est téléchargé/évalué
// que la première fois qu'on l'affiche, ce qui accélère le démarrage du launcher.
const Home = lazy(() => import('./pages/home'));
const Info = lazy(() => import('./pages/info'));
const Browser = lazy(() => import('./pages/browser'));
const Account = lazy(() => import('./pages/account'));
const Settings = lazy(() => import('./pages/settings'));


function App() {
  return (
    <BrowserRouter>
      {/* Routes */}
      {/* Suspense affiche `fallback` (ici rien) le temps qu'une page lazy se charge. */}
      <Suspense fallback={null}>
        <Routes>
          {/* Route « parente » sans chemin : Layout (barre latérale, fond…) entoure toutes les pages,
              qui s'affichent à l'emplacement <Outlet /> du Layout. */}
          <Route element={<Layout />}>
            <Route path="/" element={<Home />} />
            <Route path="/info" element={<Info />} />
            <Route path="/browser" element={<Browser />} />
            <Route path="/account" element={<Account />} />
            <Route path="/settings" element={<Settings />} />
          </Route>
        </Routes>
      </Suspense>
    </BrowserRouter>
  );
}

export default App;
