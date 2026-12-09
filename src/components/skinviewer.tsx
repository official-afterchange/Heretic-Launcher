// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Style « statue sous un halo » repris de Heretic IDP le 09/12/2026.
// ============================================================================

// Composant qui affiche le skin du joueur en 3D (rendu WebGL via la librairie `skin3d`),
// mis en scène comme sur le site Heretic IDP : un anneau de lumière (le halo) derrière
// le joueur, éclairé comme une statue de bronze, et qui se fond dans le noir à la taille.
// Le personnage s'adapte automatiquement à la taille de son conteneur.

import { useEffect, useRef } from 'react';
import { IdleAnimation, Render } from 'skin3d';
import { DEFAULT_SKIN } from '../hooks/useAccountSkin';

/** Skin à afficher : image (URL ou data URL) + modèle de bras fins ou non. */
export type SkinSource = {
    src: string;
    slim: boolean;
};


/** Angle de départ (radians) : le joueur est vu de trois quarts, comme la statue de l'IDP. */
const START_ANGLE = 0.45;

/**
 * @param skin  skin à afficher (null = skin par défaut)
 * @param muted true = joueur « éteint » (halo pâle, corps assombri), ex. quand personne n'est connecté
 */
export default function SkinViewer({ skin = null, muted = false }: { skin?: SkinSource | null; muted?: boolean }) {
    // `useRef` garde une référence vers un élément du DOM ou un objet, sans provoquer de re-rendu.
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const frameRef = useRef<HTMLDivElement | null>(null);
    const viewerRef = useRef<Render | null>(null);

    // Effet n°1 (tableau de dépendances vide = une seule fois, au montage) :
    // crée le moteur de rendu 3D et le redimensionne quand le conteneur change de taille.
    useEffect(() => {
        const canvas = canvasRef.current;
        const frame = frameRef.current;
        if (!canvas || !frame) return;

        const viewer = new Render({
            canvas,
            // Taille du conteneur, ou valeurs par défaut s'il n'est pas encore mesuré.
            width: frame.clientWidth || 220,
            height: frame.clientHeight || 293,
            // Fond transparent (valeur par défaut) : le halo dessiné en CSS reste visible derrière le joueur.
        });
        viewerRef.current = viewer;

        // Éclairage « statue » : moins de lumière ambiante, pour que les côtés tombent dans l'ombre.
        viewer.globalLight.intensity *= 0.55;
        viewer.cameraLight.intensity *= 1.15;
        // Pose de trois quarts.
        viewer.playerWrapper.rotation.y = START_ANGLE;

        // Respiration légère des bras, sauf si le système demande de réduire les animations.
        const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (!reduceMotion) viewer.animation = new IdleAnimation();

        // ResizeObserver : prévient à chaque changement de taille du conteneur.
        const resizeObserver = new ResizeObserver(([entry]) => {
            if (!entry || entry.contentRect.width === 0 || entry.contentRect.height === 0) return;
            viewer.width = entry.contentRect.width;
            viewer.height = entry.contentRect.height;
        });
        resizeObserver.observe(frame);

        // Nettoyage au démontage : on libère les ressources WebGL.
        return () => {
            resizeObserver.disconnect();
            viewerRef.current = null;
            viewer.dispose();
        };
    }, []);

    // Effet n°2 : (re)charge le skin chaque fois que la prop `skin` change.
    useEffect(() => {
        const viewer = viewerRef.current;
        if (!viewer) return;
        const source = skin?.src ?? DEFAULT_SKIN;
        // Skin du joueur : modèle connu ; skin par défaut : détection automatique.
        const model = skin ? (skin.slim ? 'slim' : 'default') : 'auto-detect';
        // `void` : on ne fait pas `await`, mais on attrape quand même les erreurs.
        void viewer.loadSkin(source, { model }).catch((error: unknown) => {
            console.error('Impossible de charger le skin :', error);
        });
    }, [skin]);

    return (
        // .haloed : la scène (halo + joueur). Ses dimensions viennent de la variable CSS --u (voir styles.css).
        <div className={`haloed${muted ? ' placeholder' : ''}`}>
            {/* L'anneau de lumière, purement décoratif. */}
            <span className="halo" aria-hidden="true" />
            {/* .figure porte le voile noir qui fond le bas du corps dans le fond. */}
            <div className="figure">
                <div className="skin-canvas-frame" ref={frameRef}>
                    <canvas ref={canvasRef} width={220} height={293} />
                </div>
            </div>
        </div>
    );
}
