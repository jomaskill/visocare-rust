import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { AcceptanceForm } from '@/components/treatment-plans/acceptance-form';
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
    totalCents: number;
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
    token: string;
    canAccept: boolean;
    accepted: { summary: string; bookedFor: string | null } | null;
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
    token,
    canAccept,
    accepted,
}: Props) {
    // Reported by the page itself, as WhatsApp fetches the link to preview it.
    useEffect(() => {
        router.post(
            `/orcamento/${token}/abertura`,
            {},
            { preserveScroll: true, preserveState: true, showProgress: false },
        );
    }, [token]);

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

                {accepted && (
                    <div
                        role="status"
                        className="space-y-1 rounded-2xl border border-emerald-100 bg-emerald-50 p-5 text-center"
                    >
                        <p className="text-sm font-semibold text-emerald-900">Orçamento aceito</p>
                        <p className="text-sm text-emerald-900">{accepted.summary}</p>
                        <p className="text-sm text-emerald-800">
                            {accepted.bookedFor
                                ? `Agendado para ${accepted.bookedFor}.`
                                : 'Aguarde o contato para combinar o horário.'}
                        </p>
                    </div>
                )}

                {canAccept && phases.length > 0 && <AcceptanceForm token={token} phases={phases} />}

                <p className="pb-4 text-center text-xs leading-relaxed text-zinc-400">
                    Este orçamento é uma estimativa e pode ser ajustado após avaliação presencial. Valores válidos por
                    14 dias.
                </p>
            </div>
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
