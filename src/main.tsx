// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Point d'entrée du frontend React (chargé par `index.html`).
// Il « monte » l'application React dans la balise <div id="root"> de la page.

import React from "react";
import ReactDOM from "react-dom/client";
import { AppProvider } from "./context/AppContext";
import App from "./App";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  // StrictMode : en développement uniquement, React exécute certains effets deux fois
  // pour aider à repérer les bugs. Aucun effet en production.
  <React.StrictMode>
    {/* AppProvider rend l'état global (config, instance, manifest…) accessible à toutes les pages. */}
    <AppProvider>
      <App />
    </AppProvider>
  </React.StrictMode>,
);
