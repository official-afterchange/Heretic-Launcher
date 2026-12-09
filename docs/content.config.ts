// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Déclare les « collections » de contenu du site de documentation (Astro + Starlight).
// Une collection = un ensemble de fichiers Markdown validés par un schéma.

import { defineCollection } from 'astro:content';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';
import { blogSchema } from 'starlight-blog/schema';

export const collections = {
  // Pages de doc (docs/content/docs/**) : schéma Starlight, étendu avec les champs
  // du plugin blog (date, auteurs, tags…) pour le journal de bord.
  docs: defineCollection({
    loader: docsLoader(),
    schema: docsSchema({ extend: (context) => blogSchema(context) })
  }),
  // Traductions de l'interface du site (libellés des menus, etc.).
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
