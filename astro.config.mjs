// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Configuration du site de documentation (Astro + thème Starlight),
// publié sur GitHub Pages par le workflow `.github/workflows/deploy.yml`.

import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import starlightBlogPlugin from 'starlight-blog';
import { ion } from "starlight-ion-theme";
import sitemap from '@astrojs/sitemap';

export default defineConfig({
  // Adresse publique du site et sous-dossier (nom du dépôt) : nécessaires pour GitHub Pages.
  site:'https://official-afterchange.github.io',
  base: '/Heretic-Launcher/',
  // Les sources du site sont dans `docs/` (et non dans `src/`, réservé au launcher).
  srcDir: './docs',
  // La racine redirige vers la version anglaise.
  redirects: {
    '/': '/Heretic-Launcher/en/'
  },
  integrations: [
    // Génère un sitemap.xml pour les moteurs de recherche.
    sitemap(),
    starlight({
      title: 'Heretic Launcher',
      social: [
        { icon: 'github', label: 'Github', href: 'https://github.com/official-afterchange/heretic-launcher' }
      ],
      customCss: ['./docs/styles/custom.css'],
      // Site bilingue : anglais par défaut, français disponible.
      defaultLocale: 'en',
      locales: {
        fr: {
          label: 'Français',
          lang: 'fr',
        },
        en: {
          label: 'English',
          lang: 'en',
        },
      },
      // Menu latéral : chaque entrée correspond à un fichier dans docs/content/docs/<langue>/.
      sidebar: [
        {
          label: 'Technical docs',
          translations: { fr: 'Documentation technique' },
          items: [
            'technical/installation',
            'technical/architecture',
            'technical/frontend',
            'technical/build',
            'technical/contributing'
          ]
        },
        {
          label: 'API',
          translations: { fr: 'API' },
          items: [
            'api/mojang',
            'api/fabric',
            'api/adoptium'
          ]
        },
        {
          label: 'Dev Log',
          translations: { fr: 'Journal de bord' },
          items: [
            // Liste automatiquement tous les fichiers du dossier blog/.
            { autogenerate: { directory: 'blog' } }
          ],
        },
        {
          label: 'Roadmap',
          translations: { fr: 'Feuille de route' },
          items: [
            'roadmap/roadmap',
          ]
        },
      ],
      // Thème visuel « ion » + plugin blog (journal de bord).
      plugins: [ion(), starlightBlogPlugin({
        title: {
          fr: 'Journal de bord',
          en: 'Dev log'
        }
      })],
    }),
  ],
  vite: {
    build: {
      // Minification CSS par esbuild (contournement d'un plantage de lightningcss avec `@layer`).
      cssMinify: 'esbuild'
    }
  }
});
