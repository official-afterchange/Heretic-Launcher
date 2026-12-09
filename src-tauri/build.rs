// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Recompilation quand les icônes changent : ajoutée via Claude Code le 09/12/2026.
// ============================================================================

// Script de build Cargo : il est compilé et exécuté AVANT la compilation de la crate.
// `tauri_build::build()` lit `tauri.conf.json`, prépare les icônes, les permissions
// (`capabilities/`) et génère le code dont la macro `tauri::generate_context!()`
// (appelée dans `lib.rs`) a besoin. Sans ce fichier, l'application ne compile pas.
fn main() {
    // Sous Windows, `icons/icon.ico` est intégré à l'exécutable par ce script, et c'est cette icône
    // que la fenêtre (donc la barre des tâches) affiche. Cargo ne relance un script de build que si
    // l'un des fichiers qu'il surveille change, et le dossier des icônes n'en faisait pas partie :
    // une icône remplacée gardait l'ancienne version dans l'exécutable. On le surveille donc aussi.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
