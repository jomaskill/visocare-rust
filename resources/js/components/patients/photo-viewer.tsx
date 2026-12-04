import { ArrowLeft, ArrowLeftRight, ArrowRight, ChevronLeft, ChevronRight, X } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type PointerEvent, type TouchEvent } from 'react';

import { photoLabels, type PhotoLabel } from '@/components/patients/photo-upload';

export interface GalleryPhoto {
    url: string;
    label: PhotoLabel;
    name: string;
}

/** The first `antes` and `depois` photos, when the procedure has both. */
export function comparisonPair(photos: GalleryPhoto[]): [GalleryPhoto, GalleryPhoto] | null {
    const before = photos.find((photo) => photo.label === 'antes');
    const after = photos.find((photo) => photo.label === 'depois');

    return before && after ? [before, after] : null;
}

function useKeys(keys: Record<string, () => void>) {
    const latest = useRef(keys);
    latest.current = keys;

    useEffect(() => {
        const press = (event: KeyboardEvent) => latest.current[event.key]?.();

        window.addEventListener('keydown', press);

        return () => window.removeEventListener('keydown', press);
    }, []);
}

const overlay = 'fixed inset-0 z-[9999] flex flex-col bg-black';
const roundButton = 'flex items-center justify-center rounded-full bg-white/10 text-white hover:bg-white/20';

export function PhotoGallery({
    photos,
    initialFilter = 'all',
    onClose,
}: {
    photos: GalleryPhoto[];
    initialFilter?: PhotoLabel | 'all';
    onClose: () => void;
}) {
    const [filter, setFilter] = useState<PhotoLabel | 'all'>(initialFilter);
    const [index, setIndex] = useState(0);
    const touchStart = useRef({ x: 0, y: 0 });

    const filtered = filter === 'all' ? photos : photos.filter((photo) => photo.label === filter);
    const labels = useMemo(() => [...new Set(photos.map((photo) => photo.label))], [photos]);
    const current = filtered[index] ?? filtered[0];

    const next = () => setIndex((at) => Math.min(at + 1, filtered.length - 1));
    const previous = () => setIndex((at) => Math.max(at - 1, 0));

    useKeys({ Escape: onClose, ArrowRight: next, ArrowLeft: previous });

    function choose(label: PhotoLabel | 'all') {
        setFilter(label);
        setIndex(0);
    }

    function swipe(event: TouchEvent) {
        const dx = event.changedTouches[0].clientX - touchStart.current.x;
        const dy = event.changedTouches[0].clientY - touchStart.current.y;

        if (Math.abs(dx) > Math.abs(dy) && Math.abs(dx) > 40) {
            if (dx > 0) {
                previous();
            } else {
                next();
            }
        }
    }

    const pill = (active: boolean) =>
        `shrink-0 rounded-full px-3 py-1 text-[10px] font-semibold tracking-wider uppercase transition-colors ${
            active ? 'bg-[#C18080] text-white' : 'text-white/50 hover:text-white'
        }`;

    return (
        <div data-photo-gallery role="dialog" aria-modal="true" aria-label="Galeria de fotos" className={overlay}>
            <div className="flex shrink-0 items-center justify-between bg-black/80 px-4 py-3 backdrop-blur-sm">
                <div className="no-scrollbar flex items-center gap-1 overflow-x-auto">
                    <button type="button" onClick={() => choose('all')} className={pill(filter === 'all')}>
                        Todas
                    </button>
                    {labels.map((label) => (
                        <button
                            key={label}
                            type="button"
                            onClick={() => choose(label)}
                            className={pill(filter === label)}
                        >
                            {photoLabels[label]}
                        </button>
                    ))}
                </div>
                <div className="ml-2 flex shrink-0 items-center gap-3">
                    <span className="text-xs text-white/40">
                        {index + 1} / {filtered.length}
                    </span>
                    <button type="button" onClick={onClose} aria-label="Fechar" className={`size-8 ${roundButton}`}>
                        <X aria-hidden="true" className="size-4" />
                    </button>
                </div>
            </div>

            <div
                className="relative flex min-h-0 flex-1 items-center justify-center px-4"
                onTouchStart={(event) => {
                    touchStart.current = { x: event.touches[0].clientX, y: event.touches[0].clientY };
                }}
                onTouchEnd={swipe}
            >
                {index > 0 && (
                    <button
                        type="button"
                        onClick={previous}
                        aria-label="Foto anterior"
                        className={`absolute left-2 z-10 size-10 transition-colors ${roundButton}`}
                    >
                        <ChevronLeft aria-hidden="true" className="size-5" />
                    </button>
                )}
                {current && (
                    <div className="relative flex max-h-full flex-col items-center gap-3">
                        <img
                            src={current.url}
                            alt={current.name}
                            draggable={false}
                            className="max-h-[65vh] max-w-full rounded-lg object-contain select-none"
                        />
                        <span className="text-xs font-semibold tracking-widest text-white/60 uppercase">
                            {current.name}
                        </span>
                    </div>
                )}
                {index < filtered.length - 1 && (
                    <button
                        type="button"
                        onClick={next}
                        aria-label="Próxima foto"
                        className={`absolute right-2 z-10 size-10 transition-colors ${roundButton}`}
                    >
                        <ChevronRight aria-hidden="true" className="size-5" />
                    </button>
                )}
            </div>

            <div className="no-scrollbar flex shrink-0 gap-2 overflow-x-auto bg-black/80 px-4 py-3">
                {filtered.map((photo, at) => (
                    <button
                        key={photo.url}
                        type="button"
                        onClick={() => setIndex(at)}
                        aria-label={`${photo.name} ${at + 1}`}
                        className={`size-12 shrink-0 overflow-hidden rounded-lg transition-all ${
                            at === index ? 'opacity-100 ring-2 ring-[#C18080]' : 'opacity-40 hover:opacity-70'
                        }`}
                    >
                        <img src={photo.url} alt="" className="size-full object-cover" />
                    </button>
                ))}
            </div>
        </div>
    );
}

export function PhotoComparison({
    before,
    after,
    onGallery,
    onClose,
}: {
    before: GalleryPhoto;
    after: GalleryPhoto;
    onGallery: () => void;
    onClose: () => void;
}) {
    const [position, setPosition] = useState(50);
    const slider = useRef<HTMLDivElement>(null);
    const dragging = useRef(false);

    useKeys({ Escape: onClose });

    function move(event: PointerEvent) {
        if (!dragging.current || !slider.current) {
            return;
        }

        const rect = slider.current.getBoundingClientRect();

        setPosition(Math.min(95, Math.max(5, ((event.clientX - rect.left) / rect.width) * 100)));
    }

    const tag =
        'rounded-full bg-black/50 px-3 py-1.5 text-xs font-bold tracking-widest text-white uppercase backdrop-blur-sm';

    return (
        <div data-photo-comparison role="dialog" aria-modal="true" aria-label="Antes & Depois" className={overlay}>
            <div className="flex shrink-0 items-center justify-between bg-black/80 px-4 py-3 backdrop-blur-sm">
                <div className="flex items-center gap-3">
                    <span className="text-sm font-medium text-white">Antes & Depois</span>
                    <span className="text-xs text-white/40">Arraste para comparar</span>
                </div>
                <div className="flex items-center gap-2">
                    <button
                        type="button"
                        onClick={onGallery}
                        className="rounded-full bg-white/10 px-3 py-1.5 text-xs text-white/60 transition-colors hover:text-white"
                    >
                        Ver galeria
                    </button>
                    <button type="button" onClick={onClose} aria-label="Fechar" className={`size-8 ${roundButton}`}>
                        <X aria-hidden="true" className="size-4" />
                    </button>
                </div>
            </div>

            <div className="flex min-h-0 flex-1 items-center justify-center overflow-hidden px-4 py-4 sm:px-6">
                <div
                    ref={slider}
                    className="relative cursor-col-resize touch-none overflow-hidden rounded-2xl bg-[#050403] shadow-2xl ring-1 ring-white/10 select-none"
                    style={{ width: 'min(92vw, 48rem, 62dvh)', aspectRatio: '4 / 5' }}
                    onPointerDown={(event) => {
                        dragging.current = true;
                        event.currentTarget.setPointerCapture(event.pointerId);
                        move(event);
                    }}
                    onPointerMove={move}
                    onPointerUp={() => (dragging.current = false)}
                    onPointerCancel={() => (dragging.current = false)}
                >
                    <img
                        src={before.url}
                        alt="Antes"
                        draggable={false}
                        className="absolute inset-0 h-full w-full object-cover"
                    />
                    <div className="absolute inset-0" style={{ clipPath: `inset(0 ${100 - position}% 0 0)` }}>
                        <img
                            src={after.url}
                            alt="Depois"
                            draggable={false}
                            className="absolute inset-0 h-full w-full object-cover"
                        />
                    </div>
                    <div
                        className="pointer-events-none absolute top-0 bottom-0 w-px bg-white/80 shadow-[0_0_12px_rgba(255,255,255,0.6)]"
                        style={{ left: `${position}%` }}
                    />
                    <div
                        className="pointer-events-none absolute top-1/2 z-10 -translate-x-1/2 -translate-y-1/2"
                        style={{ left: `${position}%` }}
                    >
                        <div className="flex size-10 items-center justify-center rounded-full bg-white shadow-xl">
                            <ArrowLeftRight aria-hidden="true" className="size-4 text-[#C18080]" />
                        </div>
                    </div>
                    <div
                        className="pointer-events-none absolute top-4 left-4"
                        style={{ opacity: position > 15 ? 1 : 0 }}
                    >
                        <span className={tag}>Antes</span>
                    </div>
                    <div
                        className="pointer-events-none absolute top-4 right-4"
                        style={{ opacity: position < 85 ? 1 : 0 }}
                    >
                        <span className={tag}>Depois</span>
                    </div>
                </div>
            </div>

            <div className="flex shrink-0 justify-center bg-black/80 py-3">
                <div className="flex items-center gap-2 text-xs text-white/30">
                    <ArrowLeft aria-hidden="true" className="size-3.5" />
                    Arraste o divisor para comparar
                    <ArrowRight aria-hidden="true" className="size-3.5" />
                </div>
            </div>
        </div>
    );
}
