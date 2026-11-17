import { createContext, useCallback, useContext, useEffect, useState, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { applyLanguage } from "../lib/i18n";

export interface Config {
    language: string;
    ram_mb: number;
    java_path: string | null;
    close_on_launch: boolean;
    selected_instance: string | null;
    player_username: string;
    installation_dir: string | null;
    selected_server_id: string | null;
}

export interface Instance {
  id: string;
  name: string;
  minecraft_version: string;
  loader: string;
  loader_version: string | null;
  server_address: string | null;
  installed: boolean;
}

export interface PackManifest {
    version: string;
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

export interface PackServer {
    id: string;
    name: string;
    address?: string | null;
    ip?: string | null;
    port?: number | null;
    minecraft?: { version: string | number } | null;
    loader?: { type: string; version?: string | null } | null;
    java?: { version: number; minimum_version?: number } | null;
    mods?: PackManifest['mods'];
}

interface AppState {
    manifest: PackManifest | null;
    manifestError: string | null;
  config: Config | null;
  instance: Instance | null;
  instances: Instance[];
  loading: boolean;
  updateConfig: (patch: Partial<Config>) => Promise<void>;
  selectInstance: (id: string) => Promise<void>;
  refresh: () => Promise<void>;
}

const AppContext = createContext<AppState | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
    const [manifest, setManifest] = useState<PackManifest | null>(null);
    const [manifestError, setManifestError] = useState<string | null>(null);
    const [config, setConfig] = useState<Config | null>(null);
    const [instance, setInstance] = useState<Instance | null>(null);
    const [instances, setInstances] = useState<Instance[]>([]);
    const [loading, setLoading] = useState(true);

    const refresh = useCallback(async () => {
        try {
            const packManifest = await invoke<PackManifest>("get_launcher_manifest");
            setManifest(packManifest);
            setManifestError(null);
            const [cfg, selected, all] = await Promise.all([
                invoke<Config>("get_config"),
                invoke<Instance>("get_selected_instance"),
                invoke<Instance[]>("list_instances"),
            ]);
            setConfig(cfg);
            if (cfg.language) applyLanguage(cfg.language);
            setInstance(selected);
            setInstances(all);
        } catch (e) {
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
                if (cfg.selected_instance) {
                    const selected = all.find((item) => item.id === cfg.selected_instance);
                    setInstance(selected ?? null);
                }
            } catch (fallbackError) {
                console.error("Chargement de la configuration locale impossible :", fallbackError);
            }
        } finally {
            setLoading(false);
        }
    }, []);

    useEffect(() => {
        refresh();
    }, [refresh]);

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
        <AppContext.Provider
        value={{ manifest, manifestError, config, instance, instances, loading, updateConfig, selectInstance, refresh }}
        >
        {children}
        </AppContext.Provider>
    );
}

export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp doit être utilisé dans <AppProvider>");
  return ctx;
}