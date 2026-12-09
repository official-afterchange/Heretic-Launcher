// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Script de build Cargo : il est compilé et exécuté AVANT la compilation de la crate.
// `tauri_build::build()` lit `tauri.conf.json`, prépare les icônes, les permissions
// (`capabilities/`) et génère le code dont la macro `tauri::generate_context!()`
// (appelée dans `lib.rs`) a besoin. Sans ce fichier, l'application ne compile pas.
fn main() {
    tauri_build::build()
}
