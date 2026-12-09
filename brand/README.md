<!-- Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026. Tous les fichiers de ce dossier ont été produits par Claude. -->

# Logo Heretic

## L'idée

**Un soleil noir qui émet de la lumière blanche.** Une éclipse : le soleil noir, légèrement décalé, laisse
une couronne de lumière plus épaisse en haut à gauche ; sept rayons soudés à la couronne s'affinent en
pointe (bords en courbe exponentielle), plus longs du côté de la lumière. C'est l'anneau de lumière du
site, éclairé comme la statue du joueur 3D (lumière venant d'en haut à gauche).

## Les fichiers

| Fichier | Usage |
|---|---|
| `svg/symbol.svg` | Symbole seul, version de référence (noir) |
| `svg/symbol-mono-f2efe9.svg` | Symbole blanc cassé, **pour les fonds noirs** (usage principal) |
| `svg/symbol-black.svg` / `symbol-white.svg` | Une couleur, noir ou blanc pur |
| `svg/symbol-small.svg` | Éclipse sans rayons, pour les favicons web de **32 px et moins** |
| `svg/symbol-small-rays.svg` | Version petite taille **avec rayons** (couronne plus épaisse, rayons larges et peu creusés), pour l'icône du launcher en 16 à 32 px |
| `svg/symbol-square.svg` | Symbole centré avec marge (avatar, réseaux sociaux) |
| `svg/lockup-horizontal*.svg` | Symbole + « HERETIC » côte à côte (en-têtes, bannières) |
| `svg/lockup-stacked*.svg` | Symbole au-dessus de « HERETIC » (affiches, écran de démarrage) |
| `svg/wordmark*.svg` | Le mot seul |
| `icons/taskbar/` | **Icône du launcher** (barre des tâches, exécutable) : sans fond, soleil noir rempli, lumière blanc cassé et fin liseré noir, lisible sur une barre claire comme sombre ; en 16/24/32 px, `symbol-small-rays.svg` (rayons épaissis) |
| `icons/app-icon.svg`, `app-icon-*.png` | Icône sur carré noir (web, PWA, réseaux sociaux) |
| `icons/favicon.svg`, `favicon.ico`, `favicon-*.png` | Favicon : éclipse seule sur carré noir (le `.ico` contient l'éclipse en 16/24/32 px et le symbole complet en 48/64/256 px) |
| `png/*-on-black-*.png` | Rendus prêts à partager, sur fond noir |
| `tools/build_logo.py` | Script qui reconstruit tous les SVG (géométrie, rayons, mot en tracés) |

## Couleurs

Celles du site, et seulement elles :

| Nom | HEX | RVB | Usage |
|---|---|---|---|
| Noir | `#000000` | 0, 0, 0 | fond principal, logo sur fond clair |
| Blanc cassé | `#f2efe9` | 242, 239, 233 | logo sur fond noir |

Le logo vit d'abord **sur le noir** : c'est là que le soleil noir et sa lumière se lisent. Sur fond
clair, utiliser la version noire (le soleil devient alors un anneau, c'est normal).

## Typographie

« HERETIC » est dessiné en **tracés** à partir de **Bodoni Moda** (Regular, grande taille optique),
espacé de 0,22 em. La police est sous licence SIL Open Font License, qui autorise son usage dans un logo.
Le site et le launcher utilisent les Didone du système (Bodoni MT, Didot…) pour leurs titres : même famille.

## Zone de protection et tailles minimales

- **Zone de protection** : autour du logo, laisser au moins l'épaisseur maximale de la couronne
  (1/10 de la largeur du symbole) sans texte ni bord.
- **Symbole complet** : 48 px minimum à l'écran, 12 mm à l'impression. En dessous, les rayons
  disparaissent : utiliser `symbol-small.svg`.
- **Logo horizontal** : 120 px de large minimum.

## À ne pas faire

- Changer le nombre, la forme ou l'orientation des rayons. En particulier, jamais de version à
  **12 rayons coudés** : un soleil noir ainsi dessiné est la *Schwarze Sonne*, symbole néonazi.
- Recentrer le soleil noir (le décalage vers le bas à droite fait la lumière).
- Ajouter un dégradé, une ombre, un contour ou une lueur.
- Utiliser d'autres couleurs que le noir et le blanc cassé.
- Étirer, incliner ou faire pivoter le logo ; arrondir les coins des icônes (le site n'a aucun arrondi).
- Réécrire « HERETIC » avec une autre police que les tracés fournis.

## Reconstruire le logo

```bash
pip install fonttools
# Police : https://github.com/google/fonts/tree/main/ofl/bodonimoda (BodoniModa[opsz,wght].ttf)
python brand/tools/build_logo.py chemin/vers/BodoniModa.ttf sortie/
```

Les icônes transparentes se reconstruisent avec
`python brand/tools/taskbar_icons.py brand/tools brand/svg <sortie>` (le liseré est recalculé à chaque taille).
Celles du launcher (`src-tauri/icons/`) se régénèrent avec
`npx tauri icon brand/icons/taskbar/taskbar-icon-1024.png -o <dossier-temporaire>` : ne copier que les
fichiers déjà présents dans `src-tauri/icons/`, puis remplacer `icon.ico` et `32x32.png` par
`brand/icons/taskbar/icon.ico` et `taskbar-icon-32.png`, dessinés avec `symbol-small-rays.svg` aux petites tailles.
Tauri exige des PNG en **RGBA** (avec transparence) : un PNG en RGB fait échouer la compilation sous Linux.

## Limites

Aucune recherche d'antériorité n'a été faite : avant de déposer la marque, faire vérifier qu'aucun logo
proche n'existe déjà (bases de marques, recherche d'image inversée).
