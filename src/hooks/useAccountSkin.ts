// ============================================================================
//  Fichier généré par Claude (Anthropic) via Claude Code le 09/12/2026.
// ============================================================================

// Hook qui récupère le skin du profil de jeu actif (commande Rust `get_account_skin`).
// Il est partagé par la barre du haut (visage 2D du joueur), l'accueil et la page Compte
// (joueur en 3D sous son halo), pour que les trois affichent le même skin.

import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useApp } from '../context/AppContext';
import type { SkinSource } from '../components/skinviewer';

/**
 * Skin par défaut (fichier du dossier public) quand le joueur n'en a pas.
 * Défini ici plutôt que dans skinviewer.tsx : la barre du haut l'utilise, et importer
 * skinviewer.tsx chargerait la librairie 3D dès le démarrage du launcher.
 */
export const DEFAULT_SKIN = `${import.meta.env.BASE_URL}assets/img/skin.png`;

/** Réponse de la commande Rust `get_account_skin`. */
type AccountSkin = {
  data_url: string;
  slim: boolean;
};

/**
 * Renvoie le skin du profil actif, ou `null` (aucun profil, pas de skin personnalisé,
 * chargement en cours, ou appli ouverte hors de Tauri) : l'appelant affiche alors le skin par défaut.
 */
export function useAccountSkin(): SkinSource | null {
  const { account } = useApp();
  const [skin, setSkin] = useState<SkinSource | null>(null);
  // On ne dépend que de l'identifiant du profil : le skin n'est rechargé que quand le profil change.
  const profileId = account?.profile?.id ?? null;

  useEffect(() => {
    setSkin(null);
    if (!profileId) return;
    // Ignore une réponse arrivée après un changement de profil ou le démontage du composant.
    let cancelled = false;
    invoke<AccountSkin | null>('get_account_skin')
      .then((result) => {
        if (!cancelled && result) setSkin({ src: result.data_url, slim: result.slim });
      })
      .catch((error: unknown) => console.error('Impossible de récupérer le skin :', error));
    return () => {
      cancelled = true;
    };
  }, [profileId]);

  return skin;
}
