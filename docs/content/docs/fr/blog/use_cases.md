---
title: Use cases
date: 2026-10-26
tags:
  - Use cases
---

# Use cases

Cette page décrit **ce que le joueur peut faire avec Heretic Launcher** et comment le launcher réagit. Chaque cas d’utilisation (UC) précise ses préconditions, son scénario nominal, ses alternatives et ce qui est vrai une fois le cas terminé.

## Périmètre actuel

* **Pas de système de compte** pour l’instant : le joueur gère une liste de pseudos locaux et choisit celui qu’il veut utiliser.
* **Serveurs gérés par le manifest** : le joueur choisit un des serveurs fournis par le manifest du modpack avant de lancer le jeu.
* **Paramètres joueur** : le joueur peut modifier la RAM allouée, le dossier d’installation, la langue de l’interface et ses mods locaux.
* **Les mods se synchronisent automatiquement** au lancement du jeu.
* La suppression de comptes, une page dédiée aux logs et la mise à jour automatique ne sont pas encore implémentées ; UC03, UC08 et UC09 décrivent des évolutions prévues.

:::note
Le système de compte (connexion via Heretic IDP) pourra ajouter de nouveaux cas d’utilisation plus tard. Cette page ne couvre que l’état actuel du launcher.
:::

## Acteurs

| Acteur | Type | Rôle |
|---|---|---|
| Joueur | Humain | Utilise le launcher |
| Serveur Minecraft | Système externe | Fournit son statut (en ligne, joueurs) |
| API mods | Système externe | Fournit la liste des mods et leurs hashs |
| Serveur de mises à jour | Système externe | Fournit les nouvelles versions du launcher |

## Vue d’ensemble

| ID | Cas d’utilisation | Acteur(s) |
|---|---|---|
| UC01 | Ajouter un pseudo | Joueur |
| UC02 | Sélectionner un pseudo | Joueur |
| UC03 | Supprimer un pseudo (prévu) | Joueur |
| UC04 | Lancer le jeu | Joueur |
| UC05 | Synchroniser les mods (automatique) | API mods |
| UC06 | Configurer le launcher | Joueur |
| UC07 | Consulter le statut du serveur | Joueur, Serveur Minecraft |
| UC08 | Consulter les logs (prévu) | Joueur |
| UC09 | Mettre à jour le launcher (prévu) | Joueur, Serveur de mises à jour |

```text
Joueur ──► Heretic Launcher ──► API mods (liste + hashs)
                │
                ├──► Serveur Minecraft (statut)
                ├──► Serveur de mises à jour
                └──► Process Java (jeu)
```

:::tip
UC05 n’est pas déclenché directement par le joueur : il est inclus dans UC04.
:::

## Gestion des pseudos

### UC01 : Ajouter un pseudo

* **Préconditions** : le launcher est ouvert.
* **Scénario nominal** :
   1. Le joueur ouvre la gestion des pseudos et saisit un pseudo.
   2. Le launcher valide le format.
   3. Le pseudo est enregistré localement et apparaît dans la liste.
* **Alternatives** : pseudo invalide (caractères ou longueur non conformes à Minecraft : 3 à 16 caractères, lettres, chiffres et `_`), pseudo déjà présent dans la liste.
* **Postcondition** : le pseudo est disponible à la sélection.

### UC02 : Sélectionner un pseudo

* **Préconditions** : au moins un pseudo existe.
* **Scénario nominal** : le joueur choisit un pseudo dans la liste, il devient le pseudo actif et est mémorisé pour les prochains lancements.
* **Alternatives** : aucun pseudo enregistré, ce qui invite à en ajouter un (UC01) et bloque le bouton « Jouer ».

### UC03 : Supprimer un pseudo (prévu)

* **Scénario nominal** : le joueur supprime un pseudo, avec confirmation. Si c’était le pseudo actif, un autre est sélectionné ou aucun.
* **Alternatives** : suppression impossible pendant que le jeu tourne avec ce pseudo.

## Jeu et mods

### UC04 : Lancer le jeu

* **Préconditions** : un pseudo est sélectionné.
* **Scénario nominal** :
   1. Le joueur choisit un serveur du modpack puis clique sur « Jouer ».
   2. Le launcher synchronise les mods (UC05).
   3. Le backend Rust construit la commande Java avec la configuration du serveur sélectionné dans le manifest, la RAM configurée et le pseudo actif.
   4. Le process Java démarre.
   5. Le launcher passe en état « jeu en cours » et enregistre la sortie dans les logs.
* **Alternatives** : aucun pseudo sélectionné, Java introuvable, échec de la synchronisation des mods (voir UC05), crash du jeu (code de sortie affiché et lien vers les logs).
* **Postcondition** : le jeu tourne avec le pseudo choisi.

### UC05 : Synchroniser les mods (automatique)

* **Déclencheur** : lancement du jeu (UC04).
* **Scénario nominal** :
   1. Le launcher interroge l’API mods.
   2. Il compare la liste et les hashs aux fichiers locaux.
   3. Il télécharge les mods manquants ou modifiés, avec une progression visible.
   4. Il supprime les mods en trop.
   5. Le lancement continue.
* **Alternatives** : API indisponible, hash incorrect après téléchargement (nouvelle tentative puis erreur), espace disque insuffisant.

## Paramètres et informations

### UC06 : Configurer le launcher

* **Scénario nominal** : le joueur modifie la RAM, le dossier d’installation, la langue de l’interface ou ses mods locaux ; les changements sont sauvegardés et utilisés par le launcher.
* **Alternatives** : un dossier ou un fichier de mod invalide est refusé avec un message d’erreur ; les changements effectués pendant que le jeu tourne s’appliquent au prochain lancement.

### UC07 : Consulter le statut du serveur

* **Scénario nominal** :
   1. Le hook `useServerStatus` appelle la commande Rust `get_server_status`.
   2. Le launcher affiche en ligne/hors ligne et le nombre de joueurs.
   3. Le statut est rafraîchi périodiquement.
* **Alternatives** : timeout ou serveur injoignable, qui s’affiche comme « hors ligne » sans bloquer le launcher.

### UC08 : Consulter les logs (prévu)

* **Scénario nominal** : le joueur ouvre la page « Logs » et voit la sortie du jeu et du launcher, avec défilement automatique pendant l’exécution.
* **Alternatives** : aucun log disponible (message vide).

## Maintenance

### UC09 : Mettre à jour le launcher (prévu)

* **Scénario nominal** :
   1. Le launcher vérifie s’il existe une nouvelle version.
   2. Il propose la mise à jour au joueur.
   3. Le joueur accepte, la mise à jour est téléchargée et installée, puis le launcher redémarre.
* **Alternatives** : pas de connexion (la vérification est ignorée), échec du téléchargement ou signature invalide (la mise à jour est annulée et l’ancienne version est conservée).

:::caution
Une mise à jour dont la signature est invalide doit toujours être rejetée : le launcher ne remplace jamais sa version actuelle par un binaire non vérifié.
:::