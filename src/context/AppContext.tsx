// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
// ============================================================================

// État global de l'application, partagé entre toutes les pages grâce au « Context » React.
//
// Contient : le manifest Heretic, la configuration, le compte connecté, l'instance sélectionnée
// et la liste des instances, ainsi que les fonctions pour les modifier.
// Toute page peut y accéder avec `const { config, manifest, ... } = useApp();`.
//
// Les interfaces TypeScript ci-dessous reproduisent la forme des structures Rust
// renvoyées par les commandes Tauri (mêmes noms de champs, en snake_case).

import { createContext, useCallback, useContext, useEffect, useState, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
// `listen` reçoit les événements envoyés par le backend Rust (`app.emit(...)`).
import { listen } from "@tauri-apps/api/event";
import { applyLanguage } from "../lib/i18n";

/** Configuration générale (miroir de `storage/config.rs`). */
export interface Config {
    language: string;
    ram_mb: number;
    java_path: string | null;
    close_on_launch: boolean;
    selected_instance: string | null;
    installation_dir: string | null;
    selected_server_id: string | null;
}

/** Profil de jeu : UUID + pseudo. */
export interface GameProfile {
    id: string;
    name: string;
}

/** Contenu de l'événement « web-login » : fin de la connexion par le site (compte ou erreur). */
export interface WebLoginEvent {
    account: Account | null;
    error: string | null;
}

/** Session Heretic-IDP telle qu'exposée par le backend (sans jeton). */
export interface Account {
    server_url: string;
    /** Site Heretic IDP (connexion, inscription, gestion du compte). */
    site_url: string;
    logged_in: boolean;
    profile: GameProfile | null;
    profiles: GameProfile[];
}

/** Instance de jeu (miroir de `storage/instance.rs`). */
export interface Instance {
  id: string;
  name: string;
  minecraft_version: string;
  loader: string;
  loader_version: string | null;
  server_address: string | null;
  installed: boolean;
}

/** Manifest Heretic (miroir de `launcher/manifest.rs`). Les champs avec `?` sont optionnels. */
export interface PackManifest {
    version: string;
    news?: unknown;
    modpack: {
        id: string | number;
        name: string;
        version: string;
        description: string;
        author: string;
        minecraft?: { version: string | number } | null;
        loader?: { type: string; version?: string | null } | null;
        java?: { version: number; minimum_version?: number } | null;
        servers?: PackServer[];
        server?: { ip?: string | null; port?: number | null } | null;
        server_address?: string | null;
        news?: unknown;
    };
    count: number;
    mods?: Array<{
        name: string;
        id: string;
        version: string;
        loader: string;
        size: number;
        sha1?: string | null;
        sha256?: string | null;
        sha512?: string | null;
        url: string;
    }>;
}

/** Un serveur du manifest. */
export interface PackServer {
    id: string;
    name: string;
    address?: string | null;
    ip?: string | null;
    port?: number | null;
    minecraft?: { version: string | number } | null;
    loader?: { type: string; version?: string | null } | null;
    java?: { version: number; minimum_version?: number } | null;
    news?: unknown;
    // Réutilise le type des mods défini dans PackManifest.
    mods?: PackManifest['mods'];
}

/** Tout ce que `useApp()` met à disposition des composants. */
interface AppState {
    manifest: PackManifest | null;
    /** Message d'erreur si le manifest n'a pas pu être chargé. */
    manifestError: string | null;
  config: Config | null;
  account: Account | null;
  setAccount: (account: Account) => void;
  /** Relit l'état du compte depuis le backend. */
  refreshAccount: () => Promise<void>;
  instance: Instance | null;
  instances: Instance[];
  /** true tant que le premier chargement n'est pas terminé. */
  loading: boolean;
  /** Modifie une partie de la config et la sauvegarde. */
  updateConfig: (patch: Partial<Config>) => Promise<void>;
  selectInstance: (id: string) => Promise<void>;
  /** Recharge manifest, config et instances. */
  refresh: () => Promise<void>;
}

// Contexte vide au départ (null) ; rempli par <AppProvider>.
const AppContext = createContext<AppState | null>(null);

/** Composant qui charge les données et les fournit à tous ses enfants. */
export function AppProvider({ children }: { children: ReactNode }) {
    const [manifest, setManifest] = useState<PackManifest | null>(null);
    const [manifestError, setManifestError] = useState<string | null>(null);
    const [config, setConfig] = useState<Config | null>(null);
    const [account, setAccount] = useState<Account | null>(null);
    const [instance, setInstance] = useState<Instance | null>(null);
    const [instances, setInstances] = useState<Instance[]>([]);
    const [loading, setLoading] = useState(true);

    // `useCallback` garde la même fonction d'un rendu à l'autre (évite des effets relancés inutilement).
    const refresh = useCallback(async () => {
        try {
            // 1) Le manifest d'abord : il crée/met à jour l'instance côté Rust.
            const packManifest = await invoke<PackManifest>("get_launcher_manifest");
            setManifest(packManifest);
            setManifestError(null);
            // 2) Puis config, instance sélectionnée et liste des instances, en parallèle.
            const [cfg, selected, all] = await Promise.all([
                invoke<Config>("get_config"),
                invoke<Instance>("get_selected_instance"),
                invoke<Instance[]>("list_instances"),
            ]);
            setConfig(cfg);
            // Applique la langue enregistrée dans la config.
            if (cfg.language) applyLanguage(cfg.language);
            setInstance(selected);
            setInstances(all);
        } catch (e) {
            // Échec (souvent : manifest injoignable et pas de cache) :
            // on affiche l'erreur mais on charge quand même ce qui est disponible en local.
            setManifestError(String(e));
            console.error("Chargement de la config impossible :", e);
            try {
                const [cfg, all] = await Promise.all([
                    invoke<Config>("get_config"),
                    invoke<Instance[]>("list_instances"),
                ]);
                setConfig(cfg);
                if (cfg.language) applyLanguage(cfg.language);
                setInstances(all);
                // Retrouve l'instance sélectionnée dans la liste.
                if (cfg.selected_instance) {
                    const selected = all.find((item) => item.id === cfg.selected_instance);
                    setInstance(selected ?? null);
                }
            } catch (fallbackError) {
                console.error("Chargement de la configuration locale impossible :", fallbackError);
            }
        } finally {
            // Exécuté dans tous les cas : le chargement initial est terminé.
            setLoading(false);
        }
    }, []);

    const refreshAccount = useCallback(async () => {
        try {
            setAccount(await invoke<Account>("get_account"));
        } catch (e) {
            console.error("Chargement du compte impossible :", e);
        }
    }, []);

    // Au montage : premier chargement des données et du compte.
    useEffect(() => {
        refresh();
        refreshAccount();
    }, [refresh, refreshAccount]);

    // Connexion par le site : le backend prévient quand le lien heretic:// est arrivé.
    // Écouté ici (et pas seulement dans la page Compte) pour que la barre du haut se mette
    // à jour même si le joueur est passé sur une autre page entre-temps.
    useEffect(() => {
        let cancelled = false;
        let unlisten: (() => void) | undefined;
        listen<WebLoginEvent>("web-login", ({ payload }) => {
            if (payload.account) setAccount(payload.account);
        }).then((stop) => {
            // `listen` est asynchrone : si le composant a déjà disparu, on se désabonne tout de suite.
            if (cancelled) stop();
            else unlisten = stop;
        }).catch((error: unknown) => console.error("Impossible d'écouter la connexion par le site :", error));
        return () => {
            cancelled = true;
            unlisten?.();
        };
    }, []);

    // Fusionne `patch` dans la config actuelle, l'envoie au backend puis met à jour l'état.
    // Ex. : updateConfig({ ram_mb: 6144 }).
    const updateConfig = useCallback(
        async (patch: Partial<Config>) => {
        if (!config) return;
        const next = { ...config, ...patch };
        await invoke("set_config", { newConfig: next });
        setConfig(next);
        },
        [config]
    );

    const selectInstance = useCallback(
        async (id: string) => {
        await invoke("select_instance", { id });
        await refresh(); // recharge la config (selected_instance) et l'instance
        },
        [refresh]
    );

    return (
        // Toutes les valeurs ci-dessous sont accessibles via useApp() dans les composants enfants.
        <AppContext.Provider
        value={{ manifest, manifestError, config, account, setAccount, refreshAccount, instance, instances, loading, updateConfig, selectInstance, refresh }}
        >
        {children}
        </AppContext.Provider>
    );
}

/** Hook d'accès à l'état global. Lève une erreur s'il est utilisé hors de <AppProvider>. */
export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp doit être utilisé dans <AppProvider>");
  return ctx;
}
