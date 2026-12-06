import { Heart } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';

import { Toaster } from '@/components/ui/sonner';
import PublicPageLayout from '@/layouts/public-page';
import {
    arrowHeadPolygon,
    badgeNumbers,
    type Box,
    type DrawingMarker,
    hasLabelOffset,
    isDrawing,
    type Marker,
    type ServiceMarker,
    strokeThicknessPx,
    svgPathFor,
    toPixels,
} from '@/lib/face-marking';

const DEFAULT_BACKGROUND_URL = '/face-draw.webp';

interface Service {
    id: string;
    label: string;
    quantity: string;
    unit: string;
    unitPrice: string;
    total: string;
}

interface Phase {
    phase: number;
    color: string;
    total: string;
    services: Service[];
}

type StoredMarker = Marker | { id: string; type: 'image'; src: string };

interface Props {
    title: string;
    patientName: string;
    backgroundUrl: string | null;
    markers: StoredMarker[];
    phaseColors: { phase: number; color: string }[];
    phases: Phase[];
    serviceCount: number;
    total: string;
}

/** The Livewire `treatment-plans.public-view` page, opened from the plan's shared link. */
export default function PublicView({
    title,
    patientName,
    backgroundUrl,
    markers,
    phaseColors,
    phases,
    serviceCount,
    total,
}: Props) {
    const [showInterestForm, setShowInterestForm] = useState(false);

    function expressInterest() {
        setShowInterestForm(false);
        toast.success('Ótimo! O consultório receberá sua mensagem em breve.');
    }

    return (
        <PublicPageLayout>
            <div className="mx-auto max-w-lg space-y-5">
                <div className="space-y-1 text-center">
                    <h1 className="font-serif text-xl font-semibold text-[#2C2C2C]">{title}</h1>
                    <p className="text-sm text-zinc-400">Plano personalizado para {patientName}</p>
                </div>

                <PlanVisual
                    backgroundUrl={backgroundUrl ?? DEFAULT_BACKGROUND_URL}
                    markers={markers}
                    phaseColors={Object.fromEntries(phaseColors.map(({ phase, color }) => [phase, color]))}
                />

                {phases.map((phase) => (
                    <div
                        key={phase.phase}
                        className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
                    >
                        <div className="flex items-center gap-2 border-b border-zinc-50 px-4 py-3">
                            <div style={{ backgroundColor: phase.color }} className="size-2.5 shrink-0 rounded-full" />
                            <span className="text-sm font-semibold text-[#2C2C2C]">Fase {phase.phase}</span>
                            <span className="ml-auto text-sm font-bold" style={{ color: phase.color }}>
                                {phase.total}
                            </span>
                        </div>
                        <div className="divide-y divide-zinc-50">
                            {phase.services.map((service) => (
                                <div key={service.id} className="flex items-center justify-between px-4 py-2.5">
                                    <div>
                                        <p className="text-sm font-medium text-zinc-800">{service.label}</p>
                                        <p className="text-xs text-zinc-400">
                                            {service.quantity} {service.unit} × {service.unitPrice}
                                        </p>
                                    </div>
                                    <span className="text-sm font-semibold text-zinc-700">{service.total}</span>
                                </div>
                            ))}
                        </div>
                    </div>
                ))}

                <div className="flex items-center justify-between rounded-2xl border border-[#DBCAC5] bg-[#FAF5F5] px-5 py-4">
                    <div>
                        <p className="text-sm font-medium text-[#2C2C2C]">Total do plano</p>
                        <p className="mt-0.5 text-xs text-zinc-400">
                            {phases.length} {phases.length === 1 ? 'fase' : 'fases'} · {serviceCount} procedimentos
                        </p>
                    </div>
                    <span className="text-xl font-bold text-[#C18080]">{total}</span>
                </div>

                {showInterestForm ? (
                    <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <p className="text-sm font-semibold text-[#2C2C2C]">Ótimo! Confirme seu interesse</p>
                        <p className="text-xs leading-relaxed text-zinc-400">
                            Ao confirmar, o consultório receberá sua solicitação e entrará em contato para agendar.
                        </p>
                        <div className="flex gap-3">
                            <button
                                type="button"
                                onClick={() => setShowInterestForm(false)}
                                className="flex-1 rounded-xl border border-zinc-200 py-2.5 text-sm font-medium text-zinc-500 transition-colors hover:bg-zinc-50"
                            >
                                Cancelar
                            </button>
                            <button
                                type="button"
                                onClick={expressInterest}
                                className="flex-1 rounded-xl bg-[#C18080] py-2.5 text-sm font-semibold text-white shadow-sm transition-all active:scale-95"
                            >
                                Confirmar interesse
                            </button>
                        </div>
                    </div>
                ) : (
                    <button
                        type="button"
                        onClick={() => setShowInterestForm(true)}
                        className="flex w-full items-center justify-center gap-2 rounded-2xl bg-[#C18080] py-4 text-sm font-semibold text-white shadow-sm transition-all active:scale-95"
                    >
                        <Heart aria-hidden="true" className="size-5" />
                        Tenho interesse — quero agendar!
                    </button>
                )}

                <p className="pb-4 text-center text-xs leading-relaxed text-zinc-400">
                    Este orçamento é uma estimativa e pode ser ajustado após avaliação presencial. Valores válidos por
                    14 dias.
                </p>
            </div>

            <Toaster position="top-center" />
        </PublicPageLayout>
    );
}

/**
 * The plan's photo with its markings drawn over it, read-only. The Livewire
 * app paints the same objects into one image on the server; here they are
 * laid over the short-lived photo link the way the marking pad shows them.
 */
function PlanVisual({
    backgroundUrl,
    markers,
    phaseColors,
}: {
    backgroundUrl: string;
    markers: StoredMarker[];
    phaseColors: Record<number, string>;
}) {
    const frame = useRef<HTMLDivElement>(null);
    const [box, setBox] = useState<Box>({ width: 0, height: 0 });
    const [source, setSource] = useState(backgroundUrl);

    useEffect(() => setSource(backgroundUrl), [backgroundUrl]);

    useEffect(() => {
        const element = frame.current;

        if (!element) {
            return;
        }

        const observer = new ResizeObserver(() => {
            const rect = element.getBoundingClientRect();
            setBox({ width: rect.width, height: rect.height });
        });
        observer.observe(element);

        return () => observer.disconnect();
    }, []);

    const legacyImage = markers.find((marker) => marker.type === 'image');
    const objects = markers.filter((marker): marker is Marker => marker.type !== 'image');
    const services = objects.filter((marker): marker is ServiceMarker => marker.type === 'service');
    const badges = badgeNumbers(objects);

    function layer(id: string) {
        return objects.findIndex((marker) => marker.id === id) + 1;
    }

    function serviceColor(marker: ServiceMarker) {
        return phaseColors[marker.phase] ?? '#C18080';
    }

    return (
        <div
            ref={frame}
            className="relative overflow-hidden rounded-2xl border border-[#DBCAC5] bg-zinc-50 shadow-sm select-none"
        >
            <img
                src={source}
                onError={() => setSource(DEFAULT_BACKGROUND_URL)}
                alt="Plano visual com marcações"
                draggable={false}
                className="block w-full"
            />

            {legacyImage && (
                <img
                    src={legacyImage.src}
                    alt=""
                    draggable={false}
                    className="pointer-events-none absolute inset-0 size-full"
                />
            )}

            {objects.filter(isDrawing).map((marker) => (
                <svg
                    key={marker.id}
                    className="pointer-events-none absolute inset-0 size-full"
                    viewBox={`0 0 ${box.width} ${box.height}`}
                    style={{ zIndex: layer(marker.id) }}
                >
                    <DrawingPath marker={marker} box={box} />
                </svg>
            ))}

            {objects.map((marker) =>
                marker.type === 'text' ? (
                    <div
                        key={marker.id}
                        style={{
                            left: `${marker.x}%`,
                            top: `${marker.y}%`,
                            borderColor: marker.color,
                            transform: 'translate(-50%, -50%)',
                            zIndex: layer(marker.id),
                        }}
                        className="absolute max-w-[14rem] rounded-lg border-2 bg-[#FFF9F4] px-3 py-1.5 text-left text-[11px] leading-snug font-semibold whitespace-normal text-[#3F3333]"
                    >
                        {marker.text}
                    </div>
                ) : marker.type === 'badge' ? (
                    <span
                        key={marker.id}
                        style={{
                            left: `${marker.x}%`,
                            top: `${marker.y}%`,
                            transform: 'translate(-50%, -50%)',
                            zIndex: layer(marker.id),
                        }}
                        className="absolute flex size-6 items-center justify-center rounded-md bg-[#2C2C2C] text-[10px] leading-none font-bold text-white"
                    >
                        {badges.get(marker.id)}
                    </span>
                ) : null,
            )}

            {services.filter(hasLabelOffset).map((marker) => (
                <svg
                    key={`leader-${marker.id}`}
                    className="pointer-events-none absolute inset-0 size-full"
                    preserveAspectRatio="none"
                >
                    <line
                        x1={`${marker.x}%`}
                        y1={`${marker.y}%`}
                        x2={`${marker.label_x}%`}
                        y2={`${marker.label_y}%`}
                        stroke="rgba(255,255,255,0.94)"
                        strokeWidth="5"
                        strokeLinecap="round"
                    />
                    <line
                        x1={`${marker.x}%`}
                        y1={`${marker.y}%`}
                        x2={`${marker.label_x}%`}
                        y2={`${marker.label_y}%`}
                        stroke={serviceColor(marker)}
                        strokeWidth="2"
                        strokeLinecap="round"
                    />
                </svg>
            ))}

            {services.map((marker) => (
                <div
                    key={`label-${marker.id}`}
                    style={{
                        left: `${marker.label_x}%`,
                        top: `${marker.label_y}%`,
                        backgroundColor: serviceColor(marker),
                        border: '1.5px solid rgba(255,255,255,0.95)',
                        boxShadow: '0 3px 10px rgba(44,44,44,0.26)',
                        transform: 'translate(-50%, -50%)',
                        zIndex: layer(marker.id),
                    }}
                    className="absolute z-20 max-w-[13rem] rounded-lg px-2.5 py-1 text-left text-[11px] leading-tight font-semibold whitespace-normal text-white"
                >
                    {marker.label}
                </div>
            ))}

            {services.map((marker) => (
                <span
                    key={`anchor-${marker.id}`}
                    style={{
                        left: `${marker.x}%`,
                        top: `${marker.y}%`,
                        backgroundColor: serviceColor(marker),
                        border: '2px solid white',
                        boxShadow: '0 2px 8px rgba(44,44,44,0.36), 0 0 0 1px rgba(44,44,44,0.12)',
                        transform: 'translate(-50%, -50%)',
                        zIndex: layer(marker.id),
                    }}
                    className="absolute z-30 flex size-8 items-center justify-center rounded-full text-xs font-bold text-white"
                >
                    {marker.phase}
                </span>
            ))}
        </div>
    );
}

function DrawingPath({ marker, box }: { marker: DrawingMarker; box: Box }) {
    const thickness = strokeThicknessPx(marker.width, box.width);
    const head =
        marker.type === 'arrow'
            ? arrowHeadPolygon(
                  toPixels({ x: marker.x1, y: marker.y1 }, box),
                  toPixels({ x: marker.x2, y: marker.y2 }, box),
                  thickness,
              )
            : null;

    return (
        <>
            <path
                d={svgPathFor(marker, box)}
                stroke={marker.color}
                strokeWidth={thickness}
                fill="none"
                strokeLinecap="round"
                strokeLinejoin="round"
            />
            {head && <polygon points={head.map((point) => `${point.x},${point.y}`).join(' ')} fill={marker.color} />}
        </>
    );
}
