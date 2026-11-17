# Heretic Launcher

Heretic Launcher is the custom Minecraft client/launcher for the Heretic ecosystem, bypassing official Microsoft/Mojang authentication via Heretic IDP.

## Tech Stack

- **App Framework:** Tauri (v2)
- **Frontend:** TypeScript, HTML, CSS
- **Backend:** Rust (Java process management, JVM argument injection)
- **Auth Protocol:** Custom Yggdrasil implementation

## Documentation

Full project documentation, setup guides, and architecture specifications can be found in the [docs/](./docs) directory:

- [Architecture & Auth Flow](./docs/architecture.md)
- [Development Setup Guide](./docs/setup.md)

## Development Setup

```bash
git clone https://github.com/official-afterchange/heretic-launcher.git
cd heretic-launcher
npm install
npm run tauri dev
```

## Stockage local (AppData)

Les données sont regroupées sous le dossier `heretic-launcher` du répertoire de données de l’application :

```text
heretic-launcher/
├── config/                  # Préférences communes du launcher
├── profiles/<pack-id>/      # Métadonnées de chaque modpack
│   └── servers/<server-id>/minecraft/
│                             # Mondes, mods, options, captures et configs propres au serveur
├── cache/minecraft/         # Versions, bibliothèques et assets partagés en lecture/cache
├── runtimes/java/           # Runtimes Java gérés
├── logs/launcher/<pack>/<server>/ # Logs Java par serveur et lancement
└── state/                  # Manifest hors ligne et marqueurs de migration
```

Un dossier d’installation personnalisé remplace uniquement la racine `profiles/`. Les caches Minecraft, Java, préférences et logs restent dans AppData. Les anciennes installations sont réorganisées au démarrage : les dossiers de cache/profils sont déplacés lorsque c’est possible, et les mondes historiques sont copiés sans écraser les fichiers existants ni supprimer leur source.

## Heretic Ecosystem
- [Heretic IDP](https://github.com/official-afterchange/heretic-idp) - The Identity Provider Backend