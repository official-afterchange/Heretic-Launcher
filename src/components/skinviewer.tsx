// ============================================================================
//  Fichier généré par Claude (Anthropic).
//  Commentaires détaillés ajoutés via Claude Code le 02/12/2026.
//  Style « statue sous un halo » repris de Heretic IDP le 09/12/2026.
//  Éclairage par une lampe en haut à droite via Claude Code le 09/12/2026.
//  Animation « il s'ennuie » (bâillements, coucou) et bras articulés via Claude Code le 09/12/2026.
// ============================================================================

// Composant qui affiche le skin du joueur en 3D (rendu WebGL via la librairie `skin3d`),
// mis en scène comme sur le site Heretic IDP : un anneau de lumière (le halo) derrière
// le joueur, éclairé par une lampe en haut à droite, et qui se fond dans le noir à la taille.
// Le personnage s'adapte automatiquement à la taille de son conteneur.

import { useEffect, useRef } from 'react';
import { Render } from 'skin3d';
import { createBoredAnimation, START_ANGLE } from './boredAnimation';
import { splitArms, type SkinModel } from './bendyArms';
import { DEFAULT_SKIN } from '../hooks/useAccountSkin';

/** Skin à afficher : image (URL ou data URL) + modèle de bras fins ou non. */
export type SkinSource = {
    src: string;
    slim: boolean;
};


// Angle de départ (START_ANGLE, en radians) : le joueur est vu de trois quarts, comme la statue de l'IDP.
// Il est défini dans boredAnimation.ts, qui s'en sert pour tourner la tête vers la caméra pendant le coucou.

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
            // Pas de contrôle à la souris (rotation, zoom) : le joueur reste dans sa pose de trois quarts.
            enableControls: false,
        });
        viewerRef.current = viewer;

        // Éclairage : une lampe en haut à droite, et assez de lumière ambiante pour que le côté
        // à l'ombre reste lisible.
        // - Lumière ambiante : 1,6 au lieu de 3 (valeur de skin3d), sinon tout est éclairé pareil, sans relief.
        // - Lampe : `cameraLight` est une lumière ponctuelle accrochée à la caméra. Par défaut elle est
        //   placée SUR la caméra et son intensité baisse avec le carré de la distance (`decay` = 2) :
        //   à ~40 unités du joueur, elle n'éclairait presque plus. On coupe cette atténuation
        //   (`decay` = 0) et on la place en haut à droite, dans le repère de la caméra (x vers la droite,
        //   y vers le haut, z vers l'arrière) : elle reste en haut à droite de l'écran même quand
        //   on fait tourner le joueur.
        viewer.globalLight.intensity = 1.6;
        viewer.cameraLight.decay = 0;
        viewer.cameraLight.intensity = 1.3;
        viewer.cameraLight.position.set(30, 34, -8);
        // Pose de trois quarts.
        viewer.playerWrapper.rotation.y = START_ANGLE;

        // Le joueur s'ennuie (regarde autour de lui, tape du pied, bâille la main devant la bouche),
        // sauf si le système demande de réduire les animations. Voir boredAnimation.ts.
        const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        if (!reduceMotion) viewer.animation = createBoredAnimation();

        // ResizeObserver : prévient à chaque changement de taille du conteneur.
        // Redimensionner un canvas WebGL efface son image : si on attendait l'image d'animation suivante
        // pour redessiner, le navigateur afficherait un canvas vide entre les deux (clignotement).
        // Ce rappel est appelé juste avant l'affichage : on change les deux dimensions d'un coup
        // (un seul effacement) et on redessine tout de suite.
        const resizeObserver = new ResizeObserver(([entry]) => {
            if (!entry) return;
            const width = Math.round(entry.contentRect.width);
            const height = Math.round(entry.contentRect.height);
            if (width === 0 || height === 0) return;
            if (width === Math.round(viewer.width) && height === Math.round(viewer.height)) return;
            viewer.setSize(width, height);
            viewer.render();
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
        // Une fois le skin chargé (et la largeur des bras connue), on coupe les bras en deux au coude
        // pour que les animations puissent les plier (voir bendyArms.ts).
        void viewer.loadSkin(source, { model })
            .then(() => splitArms(viewer.playerObject.skin as unknown as SkinModel))
            .catch((error: unknown) => {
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
