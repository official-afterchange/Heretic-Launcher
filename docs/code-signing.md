<!-- Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026. -->

# Signature des installateurs Windows (SignPath Foundation)

Sans signature, Windows affiche « Windows a protégé votre ordinateur » au lancement de l'installateur.
**SignPath Foundation** signe gratuitement les projets open source (le launcher est sous licence MIT),
avec son propre certificat, directement depuis GitHub Actions.

Le workflow [`release.yml`](../.github/workflows/release.yml) est déjà prêt : tant que SignPath n'est
pas configuré, il publie les installateurs non signés ; dès que les réglages ci-dessous existent,
il les fait signer.

## 1. Demander l'accès (une fois)

1. Relire les conditions sur <https://signpath.org/> (elles peuvent évoluer). Celles connues :
   licence open source reconnue (MIT ✔), dépôt public (✔), binaires compilés depuis le dépôt par la
   CI (✔), **double authentification (2FA)** activée sur GitHub et sur SignPath pour chaque membre
   de l'équipe, et une politique de signature visible sur la page du projet. Elle a été retirée du
   [README](../README.md) tant que les installateurs ne sont pas signés : avant la demande, y remettre
   une section *Code signing policy* avec la phrase exigée (« Free code signing provided by
   [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org) »)
   et les rôles de l'équipe (*Committers and reviewers*, *Approvers*). Le terme *Code signing policy*
   doit aussi apparaître dans les notes de release.
2. Remplir le formulaire de demande sur <https://signpath.org/apply> avec l'adresse du dépôt.
3. Attendre leur réponse : ils créent l'organisation et le projet dans SignPath.

## 2. Configurer le projet dans SignPath

Dans <https://app.signpath.io> :

1. **Trusted build system** : relier GitHub.com au projet (SignPath vérifie que les fichiers viennent
   bien d'une exécution de GitHub Actions de ce dépôt).
2. **Artifact configuration** (configuration par défaut du projet) : le workflow envoie un zip qui
   contient, à la racine, `heretic-launcher_<version>_x64-setup.exe` et `heretic-launcher_<version>_x64_en-US.msi`.

   ```xml
   <?xml version="1.0" encoding="utf-8"?>
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <zip-file>
       <pe-file path="*.exe">
         <authenticode-sign />
       </pe-file>
       <msi-file path="*.msi">
         <authenticode-sign />
       </msi-file>
     </zip-file>
   </artifact-configuration>
   ```

3. **Signing policy** : noter son nom court (*slug*), par exemple `release-signing`. Avec SignPath
   Foundation, chaque signature doit être **approuvée à la main** dans SignPath : le workflow attend
   cette approbation (jusqu'à 1 heure).
4. **Utilisateur CI** : créer un utilisateur de type *CI user*, lui donner le rôle *Submitter* sur la
   politique de signature, et copier son **jeton d'API**.

## 3. Renseigner GitHub

Dans le dépôt : *Settings → Secrets and variables → Actions*.

| Type | Nom | Valeur |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | le jeton de l'utilisateur CI |
| Variable | `SIGNPATH_ORGANIZATION_ID` | l'identifiant de l'organisation (dans l'URL de SignPath) |
| Variable | `SIGNPATH_PROJECT_SLUG` | le nom court du projet |
| Variable | `SIGNPATH_SIGNING_POLICY_SLUG` | le nom court de la politique, ex. `release-signing` |

## 4. Publier une version

```bash
# Mettre la version à jour dans package.json, src-tauri/Cargo.toml et src-tauri/tauri.conf.json, puis :
git tag v0.2.0
git push origin v0.2.0
```

1. Le workflow *Release* compile les 4 plateformes et envoie les installateurs Windows à SignPath.
2. Approuver la demande de signature dans SignPath.
3. Une release **brouillon** apparaît dans GitHub avec les installateurs signés et `SHA256SUMS.txt` :
   relire les notes, puis cliquer sur **Publier**.

## À savoir

- Seuls les installateurs (`setup.exe` et `.msi`) sont signés. Windows vérifie la signature du
  fichier téléchargé, c'est donc celle-là qui fait disparaître l'avertissement.
- SmartScreen fonctionne à la **réputation** : avec le certificat de SignPath Foundation, partagé par
  beaucoup de projets, l'avertissement disparaît en général tout de suite ou après quelques téléchargements.
- Les installateurs macOS (`.dmg`) et Linux (`.deb`) ne sont pas concernés.
