// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Configuration d'ESLint, l'outil qui analyse le code JavaScript/TypeScript
// pour signaler les erreurs probables et les mauvaises pratiques (`npx eslint src`).

import js from "@eslint/js";
import globals from "globals";
import tseslint from "typescript-eslint";
import { defineConfig } from "eslint/config";

export default defineConfig([
  // Règles JavaScript recommandées pour tous les fichiers JS/TS,
  // avec les variables globales du navigateur (window, document…) déclarées comme connues.
  { files: ["**/*.{js,mjs,cjs,ts,mts,cts}"], plugins: { js }, extends: ["js/recommended"], languageOptions: { globals: globals.browser } },
  // Règles recommandées spécifiques à TypeScript.
  tseslint.configs.recommended,
]);
