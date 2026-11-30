---
title: Architecture
description: Vue d'ensemble technique de Heretic Launcher
---

Heretic Launcher est un launcher Minecraft personnalisé, construit avec **Tauri v2**. Chaque launcher est relié à **un seul modpack**, décrit par un **manifest** distant. Le modpack peut proposer plusieurs serveurs : le joueur en choisit un sur l'accueil, et chaque serveur dispose de son propre dossier de jeu isolé.

## Vue d'ensemble

```text
┌──────────────────────────────────────────────┐
│               Heretic Launcher               │
│                                              │
│  ┌────────────────┐      ┌────────────────┐  │
│  │ Frontend       │      │ Backend        │  │
│  │ React + TS     │◄────►│ Rust (Tauri)   │  │
│  │                │ IPC  │                │  │
│  └────────────────┘      └───────┬────────┘  │
└──────────────────────────────────┼───────────┘
                                   │ lance
                                   ▼
                           ┌──────────────┐      ┌─────────────┐
                           │ Processus    │─────►│ Serveur     │
                           │ Java         │      │ Minecraft   │
                           │ (Minecraft)  │      └─────────────┘
                           └──────────────┘
```

## Les couches

### Frontend (React + TypeScript)

L'interface affiche quatre pages :

| Page | Rôle |
| --- | --- |
| Home | Choisir un serveur du modpack, voir son statut et lancer le jeu |
| Account | Gérer le pseudo du joueur, avec un aperçu 3D de la skin |
| Info | Informations sur le développeur |
| Settings | RAM, dossier d'installation, Java, langue et mods locaux |

Le frontend ne contient aucune logique sensible. Il appelle le backend par les commandes Tauri et affiche l'état renvoyé (progression, erreurs, statut du jeu).

### Backend (Rust)

Le backend s'occupe de tout ce qui touche au système :

- la **récupération et la validation du manifest** (avec un cache hors ligne si l'API ne répond pas) ;
- la **vérification et le téléchargement** des fichiers du jeu (client, bibliothèques, ressources, Fabric) ;
- la **synchronisation des mods du modpack** (vérification taille et SHA-1/256/512, suppression des mods gérés obsolètes) ;
- la **détection de Java** et le choix de la version adaptée (chemin configuré → Java système → Temurin géré → téléchargement Adoptium sous Windows x64) ;
- la **construction de la commande Java** et l'injection des arguments JVM ;
- le **lancement et le suivi du processus** Minecraft, avec écriture des logs dans des fichiers par serveur ;
- la **lecture et l'écriture de la configuration** du launcher (mémoire allouée, chemin de Java, langue, dossier d'installation, serveur choisi) et la migration des anciennes arborescences AppData.

## Cycle de lancement du jeu

1. Le joueur choisit un serveur et clique sur **Jouer** dans la page Home.
2. Le frontend appelle la commande Tauri `launch_instance` avec l'identifiant du serveur.
3. Le backend résout les réglages du serveur depuis le manifest (version de Minecraft, loader, Java, mods).
4. Il vérifie que les fichiers du jeu sont présents et à jour, télécharge ceux qui manquent et synchronise les mods.
5. Il localise (ou installe) Java et assemble la commande de lancement, en ajoutant le serveur via Quick Play (`--quickPlayMultiplayer`).
6. Il démarre le processus Minecraft et envoie son état au frontend.
7. À la fermeture du jeu, le backend libère le processus et remet l'interface à l'état initial.

## Structure du dépôt

```text
heretic-launcher/
├── src/                       ← frontend React
│   ├── pages/                 ← Home, Account, Info, Settings
│   ├── components/            ← composants partagés (visualiseur de skin 3D)
│   ├── context/AppContext.tsx ← config, instance et manifest partagés entre les pages
│   ├── hooks/useServerStatus.ts
│   └── lib/                   ← i18n (fr, en)
├── src-tauri/                 ← backend Rust
│   ├── src/
│   │   ├── main.rs, lib.rs    ← point d'entrée, état Tauri, enregistrement des commandes
│   │   ├── commands/          ← commandes exposées au frontend
│   │   │   ├── launch.rs      ← Java, synchro des mods, arguments, lancement
│   │   │   ├── settings.rs    ← dossier d'installation, mods locaux
│   │   │   └── config.rs, instance.rs, minecraft.rs (statut serveur)
│   │   ├── launcher/          ← moteur de jeu
│   │   │   ├── manifest.rs    ← récupération, validation et cache du manifest
│   │   │   └── version.rs, prepare.rs, download.rs
│   │   └── storage/           ← config, instances, chemins AppData et migrations
│   ├── Cargo.toml
│   └── tauri.conf.json
├── .github/workflows/ci.yml   ← tests et builds multi-plateformes
└── docs/                      ← cette documentation
```

## Stockage local (AppData)

```text
heretic-launcher/
├── config/                          ← préférences communes
├── profiles/<pack-id>/servers/<server-id>/minecraft/
│                                    ← mondes, mods, options par serveur
├── cache/minecraft/                 ← versions, librairies, assets partagés
├── runtimes/java/                   ← Java gérés par le launcher
├── logs/launcher/<pack>/<server>/   ← logs Java par serveur et lancement
└── state/                           ← manifest hors ligne et marqueurs de migration
```

Un dossier d'installation personnalisé remplace uniquement la racine `profiles/`. Les anciennes installations sont réorganisées au démarrage, sans jamais écraser ni supprimer les données du joueur.

## Choix techniques

- **Tauri v2 plutôt qu'Electron** : exécutable beaucoup plus léger, puisqu'il utilise le moteur web du système au lieu d'embarquer Chromium, et backend en Rust.
- **Rust pour le backend** : gestion fiable des processus et des fichiers, sans runtime supplémentaire à installer chez le joueur.
- **React + TypeScript pour le frontend** : composants réutilisables et typage des échanges avec le backend.
- **Un modpack par launcher, piloté par un manifest** : c'est le côté serveur qui décide des serveurs, versions et mods disponibles ; le joueur choisit seulement un serveur. L'interface reste simple tout en gérant plusieurs serveurs.
- **Dossier de jeu par serveur, cache partagé** : mondes et mods sont isolés par serveur, alors que les fichiers lourds de Minecraft ne sont téléchargés qu'une fois.