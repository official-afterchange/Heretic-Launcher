// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// Hook React qui interroge régulièrement un serveur Minecraft (via la commande Rust
// `get_server_status`) pour afficher s'il est en ligne, le nombre de joueurs et le ping.

import { useEffect, useState } from "react";
// `invoke` appelle une commande Rust ; `isTauri` indique si on tourne dans l'appli
// (et pas dans un simple navigateur, par exemple avec `npm run dev`).
import { invoke, isTauri } from "@tauri-apps/api/core";

/** Même forme que la structure Rust `ServerStatus` (commands/minecraft.rs). */
export interface ServerStatus {
  online: boolean;
  players_online: number;
  players_max: number;
  ping_ms: number;
}

/**
 * @param address    adresse « hôte:port » du serveur (rien = pas de requête)
 * @param intervalMs intervalle entre deux rafraîchissements (30 s par défaut ; `30_000` = 30000)
 * @returns `status` (null si inconnu) et `loading` (true pendant la première requête)
 */
export function useServerStatus(address: string | null | undefined, intervalMs = 30_000) {
  const [status, setStatus] = useState<ServerStatus | null>(null);
  const [loading, setLoading] = useState(true);

  // L'effet se relance chaque fois que l'adresse ou l'intervalle change.
  useEffect(() => {
    // Pas d'adresse, ou hors de Tauri : rien à interroger.
    if (!address || !isTauri()) {
      setStatus(null);
      setLoading(false);
      return;
    }

    // `cancelled` évite de mettre à jour l'état après que le composant a disparu
    // (ou que l'adresse a changé) si une réponse arrive en retard.
    let cancelled = false;
    setLoading(true);

    const fetchStatus = async () => {
      try {
        const res = await invoke<ServerStatus>("get_server_status", { address });
        if (!cancelled) setStatus(res);
      } catch (e) {
        console.error(e);
        if (!cancelled) setStatus(null);
      } finally {
        if (!cancelled) setLoading(false);
      }
    };

    // Première requête immédiate, puis répétée à intervalle régulier.
    fetchStatus();
    const id = setInterval(fetchStatus, intervalMs);

    // Fonction de nettoyage : appelée quand le composant disparaît ou avant de relancer l'effet.
    return () => {
      cancelled = true;
      clearInterval(id);
    };
  }, [address, intervalMs]);

  return { status, loading };
}
