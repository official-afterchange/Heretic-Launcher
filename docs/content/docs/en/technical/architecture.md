---
title: Architecture
description: Technical overview of Heretic Launcher
---

Heretic Launcher is a custom Minecraft launcher built with **Tauri v2**. Each launcher is tied to **a single modpack**, described by a remote **manifest**. The modpack can expose several servers: the player picks one on the home page, and each server gets its own isolated game folder.

## Overview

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
                                   │ launches
                                   ▼
                           ┌──────────────┐      ┌─────────────┐
                           │ Java         │─────►│ Minecraft   │
                           │ process      │      │ server      │
                           │ (Minecraft)  │      └─────────────┘
                           └──────────────┘
```

## Layers

### Frontend (React + TypeScript)

The interface has four pages:

| Page | Purpose |
| --- | --- |
| Home | Pick a modpack server, see its status, and launch the game |
| Account | Manage the player's username, with a 3D skin preview |
| Info | Information about the developer |
| Settings | RAM, installation folder, Java, language, and local mods |

The frontend contains no sensitive logic. It calls the backend through Tauri commands and displays the returned state (progress, errors, game status).

### Backend (Rust)

The backend handles everything that touches the system:

- **fetching and validating the manifest** (with an offline cache when the API is unreachable);
- **checking and downloading** the game files (client, libraries, assets, Fabric);
- **syncing the modpack mods** (size and SHA-1/256/512 checks, removal of outdated managed mods);
- **detecting Java** and choosing a suitable version (configured path → system Java → managed Temurin → Adoptium download on Windows x64);
- **building the Java command** and injecting the JVM arguments;
- **launching and monitoring** the Minecraft process, writing its logs to per-server files;
- **reading and writing** the launcher configuration (allocated memory, Java path, language, installation folder, selected server) and migrating older AppData layouts.

## Game launch cycle

1. The player picks a server and clicks **Play** on the Home page.
2. The frontend calls the `launch_instance` Tauri command with the server id.
3. The backend resolves the server's settings from the manifest (Minecraft version, loader, Java, mods).
4. It checks that the game files are present and up to date, downloads any that are missing, and syncs the mods.
5. It locates (or installs) Java and assembles the launch command, adding the server through Quick Play (`--quickPlayMultiplayer`).
6. It starts the Minecraft process and sends its status to the frontend.
7. When the game closes, the backend releases the process and resets the interface to its initial state.

## Repository structure

```text
heretic-launcher/
├── src/                       ← React frontend
│   ├── pages/                 ← Home, Account, Info, Settings
│   ├── components/            ← shared components (3D skin viewer)
│   ├── context/AppContext.tsx ← config, instance and manifest shared across pages
│   ├── hooks/useServerStatus.ts
│   └── lib/                   ← i18n (fr, en)
├── src-tauri/                 ← Rust backend
│   ├── src/
│   │   ├── main.rs, lib.rs    ← entry point, Tauri state, command registration
│   │   ├── commands/          ← commands exposed to the frontend
│   │   │   ├── launch.rs      ← Java, mod sync, argument building, launch
│   │   │   ├── settings.rs    ← installation folder, local mods
│   │   │   └── config.rs, instance.rs, minecraft.rs (server status)
│   │   ├── launcher/          ← game engine
│   │   │   ├── manifest.rs    ← fetching, validating and caching the manifest
│   │   │   └── version.rs, prepare.rs, download.rs
│   │   └── storage/           ← config, instances, AppData paths and migrations
│   ├── Cargo.toml
│   └── tauri.conf.json
├── .github/workflows/ci.yml   ← tests and multi-platform builds
└── docs/                      ← this documentation
```

## Local storage (AppData)

```text
heretic-launcher/
├── config/                          ← shared preferences
├── profiles/<pack-id>/servers/<server-id>/minecraft/
│                                    ← worlds, mods, options per server
├── cache/minecraft/                 ← shared versions, libraries, assets
├── runtimes/java/                   ← launcher-managed Java runtimes
├── logs/launcher/<pack>/<server>/   ← Java logs per server and launch
└── state/                           ← offline manifest and migration markers
```

A custom installation folder only replaces the `profiles/` root. Older installs are reorganized on startup without ever overwriting or deleting player data.

## Technical choices

- **Tauri v2 over Electron**: a much lighter executable, since it uses the system's web engine instead of bundling Chromium, with a Rust backend.
- **Rust for the backend**: reliable process and file handling, with no extra runtime for the player to install.
- **React + TypeScript for the frontend**: reusable components and typed exchanges with the backend.
- **One modpack per launcher, driven by a manifest**: the server side decides which servers, versions, and mods are available; the player only picks a server. This keeps the interface simple while supporting several servers.
- **Per-server game folders, shared cache**: worlds and mods are isolated per server, while the heavy Minecraft files are downloaded only once.