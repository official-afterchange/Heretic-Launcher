import { useEffect, useRef } from 'react';
import { Render } from 'skin3d';

export type SkinSource = {
    src: string;
    slim: boolean;
};

const DEFAULT_SKIN = `${import.meta.env.BASE_URL}assets/img/skin.png`;

export default function SkinViewer({ skin = null }: { skin?: SkinSource | null }) {
    const canvasRef = useRef<HTMLCanvasElement | null>(null);
    const frameRef = useRef<HTMLDivElement | null>(null);
    const viewerRef = useRef<Render | null>(null);

    useEffect(() => {
        const canvas = canvasRef.current;
        const frame = frameRef.current;
        if (!canvas || !frame) return;

        const viewer = new Render({
            canvas,
            width: frame.clientWidth || 220,
            height: frame.clientHeight || 293,
        });
        viewerRef.current = viewer;

        const resizeObserver = new ResizeObserver(([entry]) => {
            if (!entry || entry.contentRect.width === 0 || entry.contentRect.height === 0) return;
            viewer.width = entry.contentRect.width;
            viewer.height = entry.contentRect.height;
        });
        resizeObserver.observe(frame);

        return () => {
            resizeObserver.disconnect();
            viewerRef.current = null;
            viewer.dispose();
        };
    }, []);

    useEffect(() => {
        const viewer = viewerRef.current;
        if (!viewer) return;
        const source = skin?.src ?? DEFAULT_SKIN;
        const model = skin ? (skin.slim ? 'slim' : 'default') : 'auto-detect';
        void viewer.loadSkin(source, { model }).catch((error: unknown) => {
            console.error('Impossible de charger le skin :', error);
        });
    }, [skin]);

    return (
        <div className="skin-canvas-frame" ref={frameRef}>
            <canvas ref={canvasRef} width={220} height={293} />
        </div>
    );
}
