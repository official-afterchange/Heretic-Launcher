---
title: Use cases
date: 2026-10-26
tags:
  - Use cases
---

# Use cases

This page describes **what the player can do with Heretic Launcher** and how the launcher responds. Each use case (UC) lists its preconditions, its main scenario, its alternatives, and what is true once the case is complete.

## Current scope

* **No account system** for now: the player manages a list of local usernames and picks the one they want to use.
* **Manifest-managed servers**: the player selects one of the servers provided by the modpack manifest before launching.
* **Player settings**: the player can change allocated RAM, the installation root, interface language, and local mods.
* **Mods sync automatically** when the game is launched.
* Account deletion, a dedicated logs page, and self-updating are not implemented yet; UC03, UC08, and UC09 below describe planned behavior.

:::note
The account system (login through Heretic IDP) may add new use cases later. This page only covers the launcher as it currently stands.
:::

## Actors

| Actor | Type | Role |
|---|---|---|
| Player | Human | Uses the launcher |
| Minecraft server | External system | Provides its status (online, players) |
| Mods API | External system | Provides the list of mods and their hashes |
| Update server | External system | Provides new launcher versions |

## Overview

| ID | Use case | Actor(s) |
|---|---|---|
| UC01 | Add a username | Player |
| UC02 | Select a username | Player |
| UC03 | Delete a username (planned) | Player |
| UC04 | Launch the game | Player |
| UC05 | Sync mods (automatic) | Mods API |
| UC06 | Configure the launcher | Player |
| UC07 | View the server status | Player, Minecraft server |
| UC08 | View the logs (planned) | Player |
| UC09 | Update the launcher (planned) | Player, Update server |

```text
Player ──► Heretic Launcher ──► Mods API (list + hashes)
                │
                ├──► Minecraft server (status)
                ├──► Update server
                └──► Java process (game)
```

:::tip
UC05 is not triggered directly by the player: it is included in UC04.
:::

## Username management

### UC01: Add a username

* **Preconditions**: the launcher is open.
* **Main scenario**:
   1. The player opens the username manager and enters a username.
   2. The launcher validates the format.
   3. The username is saved locally and appears in the list.
* **Alternatives**: invalid username (characters or length that don’t meet Minecraft rules: 3 to 16 characters, letters, digits and `_`), username already in the list.
* **Postcondition**: the username is available for selection.

### UC02: Select a username

* **Preconditions**: at least one username exists.
* **Main scenario**: the player picks a username from the list; it becomes the active username and is remembered for future launches.
* **Alternatives**: no username saved, which prompts the player to add one (UC01) and disables the “Play” button.

### UC03: Delete a username (planned)

* **Main scenario**: the player deletes a username, with a confirmation step. If it was the active username, another one is selected, or none.
* **Alternatives**: deletion is not possible while the game is running with that username.

## Game and mods

### UC04: Launch the game

* **Preconditions**: a username is selected.
* **Main scenario**:
   1. The player selects a server from the modpack and clicks “Play”.
   2. The launcher syncs the mods (UC05).
   3. The Rust backend builds the Java command using the selected server's manifest settings, configured RAM, and active username.
   4. The Java process starts.
   5. The launcher switches to a “game running” state and records the output in the logs.
* **Alternatives**: no username selected, Java not found, mod sync failure (see UC05), game crash (exit code displayed and a link to the logs).
* **Postcondition**: the game is running with the chosen username.

### UC05: Sync mods (automatic)

* **Trigger**: game launch (UC04).
* **Main scenario**:
   1. The launcher queries the Mods API.
   2. It compares the list and hashes against the local files.
   3. It downloads missing or modified mods, with visible progress.
   4. It removes extra mods.
   5. The launch continues.
* **Alternatives**: API unavailable, wrong hash after download (retry, then error), not enough disk space.

## Settings and information

### UC06: Configure the launcher

* **Main scenario**: the player changes allocated RAM, installation root, interface language, or local mods; the changes are saved and used by the launcher.
* **Alternatives**: invalid folder or mod selection is rejected with an error; changes made while the game is running apply to the next launch.

### UC07: View the server status

* **Main scenario**:
   1. The `useServerStatus` hook calls the Rust command `get_server_status`.
   2. The launcher shows online/offline and the player count.
   3. The status is refreshed periodically.
* **Alternatives**: timeout or unreachable server, shown as “offline” without blocking the launcher.

### UC08: View the logs (planned)

* **Main scenario**: the player opens the “Logs” page and sees the output of the game and the launcher, with auto-scroll while the game is running.
* **Alternatives**: no logs available (empty-state message).

## Maintenance

### UC09: Update the launcher (planned)

* **Main scenario**:
   1. The launcher checks whether a new version exists.
   2. It offers the update to the player.
   3. The player accepts, the update is downloaded and installed, and the launcher restarts.
* **Alternatives**: no connection (the check is skipped), download failure or invalid signature (the update is cancelled and the current version is kept).

:::caution
An update with an invalid signature must always be rejected: the launcher never replaces its current version with an unverified binary.
:::