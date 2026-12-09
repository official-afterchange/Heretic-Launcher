// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Module `launcher` : tout ce qui sert à installer et préparer une version de Minecraft.

pub mod download; // téléchargement de fichiers avec vérification d'empreinte (SHA-1)
pub mod manifest; // manifest Heretic : liste des serveurs, modpacks et versions à installer
pub mod prepare; //  installation complète d'une version (jar, librairies, assets, mods…)
pub mod version; //  lecture des fichiers de version Mojang / Fabric et des règles par OS
