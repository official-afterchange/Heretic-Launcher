// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Configuration de Vite, l'outil qui compile et sert le frontend React
// (serveur de développement avec rechargement à chaud, et build de production dans `dist/`).

import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// Adresse fournie par Tauri quand on développe sur un autre appareil (mobile) ; sinon vide.
const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  // Plugin React : support du JSX/TSX et du rafraîchissement rapide des composants.
  plugins: [react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  // (ne pas effacer le terminal, pour garder visibles les erreurs de compilation Rust)
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  // (le port 1420 doit correspondre à `devUrl` dans tauri.conf.json)
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    // Rechargement à chaud (HMR) via WebSocket sur le port 1421 quand `host` est défini.
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      // (le code Rust est surveillé et recompilé par Tauri lui-même)
      ignored: ["**/src-tauri/**"],
    },
  },
}));
