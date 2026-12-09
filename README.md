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

## License

[MIT](./LICENSE)

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

Windows installers published on the [Releases](https://github.com/official-afterchange/Heretic-Launcher/releases) page are built from this repository by GitHub Actions ([release workflow](./.github/workflows/release.yml)) and signed only after manual approval. Only the project's own build outputs are signed.

Team roles:

- Committers and reviewers: [AfterChange](https://github.com/official-afterchange)
- Approvers: [AfterChange](https://github.com/official-afterchange)

### Privacy policy

Heretic Launcher only contacts other systems to do what the player asks of it: log in, install and launch the game, and show the server's status and news. It sends no telemetry and no analytics. It connects to:

- the Heretic account server (Heretic IDP): login through the website, session refresh, player skin;
- the Heretic launcher API: the manifest of servers, modpack, mods and news;
- the selected Minecraft server: status and player count (Server List Ping);
- Mojang (`piston-meta.mojang.com`, `libraries.minecraft.net`, `resources.download.minecraft.net`), Fabric (`meta.fabricmc.net`, `maven.fabricmc.net`), Adoptium (`api.adoptium.net`) and authlib-injector (`authlib-injector.yushi.moe`): game, loader, Java and library downloads;
- the download addresses of the mods listed in the manifest.

The login session (without the password, which is only ever typed on the website) and the settings are stored locally, in the launcher's data folder.

## Heretic Ecosystem
- [Heretic IDP](https://github.com/official-afterchange/heretic-idp) - The Identity Provider Backend