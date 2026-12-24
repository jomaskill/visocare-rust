import {
    ArrowUpRight,
    Circle,
    Hash,
    type LucideIcon,
    Minus,
    MousePointerClick,
    Pencil,
    SquarePen,
    Tag,
    Trash2,
    Undo2,
    X,
} from 'lucide-react';
import { type PointerEvent as ReactPointerEvent, type ReactNode, useEffect, useRef, useState } from 'react';

import {
    appendStrokePoint,
    arrowHeadPolygon,
    badgeNumbers,
    type Box,
    createSegment,
    defaultLabelPosition,
    type DrawingMarker,
    formatCurrency,
    type ImageMarker,
    formatQuantity,
    formatUnit,
    generateId,
    hasLabelOffset,
    hasMoved,
    hintFor,
    isDrawing,
    LINE_WIDTH_THICK,
    LINE_WIDTH_THIN,
    type Marker,
    moveEndpoint,
    parsePriceInput,
    type Point,
    roundCoordinate,
    type SegmentMarker,
    type ServiceMarker,
    serviceTotal,
    strokeThicknessPx,
    type Style,
    svgPathFor,
    toPixels,
    type Tool,
    toolLabels,
    translateMarker,
} from '@/lib/face-marking';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

export interface CatalogItem {
    name: string;
    unit: string;
    defaultPrice: number;
}

interface Props {
    markers: Marker[];
    onChange: (markers: Marker[]) => void;
    defaultBackgroundUrl: string;
    /** The patient's photo, offered as the other background once chosen. */
    photoUrl?: string | null;
    /**
     * The plan's service tool, its sheets, the "Fundo" switcher and the
     * budget summary. A procedure's pad has none of them.
     */
    services?: boolean;
    catalog?: CatalogItem[];
    phaseColors?: Record<number, string>;
    textColors: string[];
    inks: string[];
}

interface ServiceForm {
    label: string;
    unit: string;
    quantity: string;
    unitPrice: string;
    phase: number;
}

interface Drag {
    pointerId: number;
    kind: 'object' | 'label' | 'endpoint';
    id: string;
    which?: 'start' | 'end';
    start: Point;
    last: Point;
    moved: boolean;
}

interface Gesture {
    pointerId: number;
    points: [number, number][];
    start: Point;
    end: Point;
}

const tools: { tool: Tool; icon: LucideIcon }[] = [
    { tool: 'select', icon: MousePointerClick },
    { tool: 'stroke', icon: Pencil },
    { tool: 'text', icon: SquarePen },
    { tool: 'arrow', icon: ArrowUpRight },
    { tool: 'line', icon: Minus },
    { tool: 'ellipse', icon: Circle },
    { tool: 'badge', icon: Hash },
    { tool: 'service', icon: Tag },
];

const phases = [1, 2, 3, 4];

const blankServiceForm: ServiceForm = { label: '', unit: 'unidade', quantity: '1', unitPrice: '', phase: 1 };

const inputClasses =
    'w-full rounded-lg border border-zinc-200 px-3 py-2 text-sm focus:border-[#C18080] focus:ring-1 focus:ring-[#C18080] focus:outline-none';

/**
 * The Livewire `face-marking-pad` both plans and procedures mount. On a plan
 * it carries the service tool, its sheets and the "Resumo do orçamento"
 * totals; on a procedure only the drawing tools.
 */
export function FaceMarkingPad({
    markers,
    onChange,
    defaultBackgroundUrl,
    photoUrl = null,
    services: withServices = true,
    catalog = [],
    phaseColors = {},
    textColors,
    inks,
}: Props) {
    const frame = useRef<HTMLDivElement>(null);
    const history = useRef<Marker[][]>([]);
    const latest = useRef(markers);
    const drag = useRef<Drag | null>(null);
    const gesture = useRef<Gesture | null>(null);
    const [box, setBox] = useState<Box>({ width: 0, height: 0 });
    const [showPhoto, setShowPhoto] = useState(false);
    const [backgroundState, setBackgroundState] = useState<'loading' | 'ready' | 'error'>('loading');
    const [tool, setTool] = useState<Tool>('select');
    const [selectedId, setSelectedId] = useState<string | null>(null);
    const [style, setStyle] = useState<Style>({ color: inks[0] ?? '#C18080', width: LINE_WIDTH_THIN });
    const [preview, setPreview] = useState<DrawingMarker | null>(null);
    const [textDraft, setTextDraft] = useState<Point | null>(null);
    const [textInput, setTextInput] = useState('');
    const [pendingPin, setPendingPin] = useState<Point | null>(null);
    const [editingServiceId, setEditingServiceId] = useState<string | null>(null);
    const [serviceForm, setServiceForm] = useState<ServiceForm>(blankServiceForm);

    latest.current = markers;

    const backgroundUrl = showPhoto && photoUrl ? photoUrl : defaultBackgroundUrl;
    const selected = markers.find((marker) => marker.id === selectedId) ?? null;
    const services = withServices ? markers.filter((marker): marker is ServiceMarker => marker.type === 'service') : [];
    const legacyImage = markers.find((marker): marker is ImageMarker => marker.type === 'image') ?? null;
    const badges = badgeNumbers(markers);
    const hint = hintFor(tool);
    const formTotal = Number(serviceForm.quantity || 0) * parsePriceInput(serviceForm.unitPrice);

    useEffect(() => {
        setShowPhoto(photoUrl !== null);
    }, [photoUrl]);

    useEffect(() => {
        setBackgroundState('loading');
    }, [backgroundUrl]);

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

    function layer(id: string) {
        return markers.findIndex((marker) => marker.id === id) + 1;
    }

    function markerColor(marker: ServiceMarker) {
        return phaseColors[marker.phase] ?? phaseColors[1];
    }

    function pointFrom(event: { clientX: number; clientY: number }): Point {
        const rect = frame.current!.getBoundingClientRect();

        return {
            x: ((event.clientX - rect.left) / rect.width) * 100,
            y: ((event.clientY - rect.top) / rect.height) * 100,
        };
    }

    function remember() {
        history.current.push(latest.current);

        if (history.current.length > 30) {
            history.current.shift();
        }
    }

    function commit(next: Marker[]) {
        remember();
        onChange(next);
    }

    function undo() {
        const previous = history.current.pop();

        if (previous) {
            onChange(previous);
        }
    }

    function selectTool(next: Tool) {
        setTool(next);
        setSelectedId(null);
        setPendingPin(null);
        setEditingServiceId(null);
        setTextDraft(null);
    }

    function place(marker: Marker) {
        commit([...latest.current, marker]);
        selectTool('select');
    }

    function deleteSelected() {
        if (!selectedId || !window.confirm('Remover esta marcação?')) {
            return;
        }

        commit(markers.filter((marker) => marker.id !== selectedId));

        if (editingServiceId === selectedId) {
            setEditingServiceId(null);
        }

        setSelectedId(null);
    }

    function restyleSelected(patch: Partial<Style>) {
        if (!selected || selected.type === 'badge' || selected.type === 'service' || selected.type === 'image') {
            return;
        }

        commit(markers.map((marker) => (marker.id === selected.id ? ({ ...marker, ...patch } as Marker) : marker)));
    }

    function editSelectedText(text: string) {
        onChange(
            markers.map((marker) =>
                marker.id === selectedId && marker.type === 'text' ? { ...marker, text } : marker,
            ),
        );
    }

    function addText() {
        const text = textInput.trim();

        if (!text || !textDraft) {
            return;
        }

        place({ id: generateId(), type: 'text', ...textDraft, text: text.slice(0, 120), color: style.color });
        setTextInput('');
    }

    function selectCatalogItem(item: CatalogItem) {
        setServiceForm((form) => ({
            ...form,
            label: item.name,
            unit: item.unit,
            unitPrice: formatMoney(String(item.defaultPrice)),
        }));
    }

    function addService() {
        if (!serviceForm.label.trim() || !pendingPin) {
            return;
        }

        const label = defaultLabelPosition(pendingPin.x, pendingPin.y);
        const quantity = Number(serviceForm.quantity);
        const unitPrice = parsePriceInput(serviceForm.unitPrice);

        place({
            id: generateId(),
            type: 'service',
            ...pendingPin,
            label_x: label.x,
            label_y: label.y,
            label: serviceForm.label,
            unit: serviceForm.unit,
            quantity,
            unit_price: unitPrice,
            total: quantity * unitPrice,
            phase: serviceForm.phase,
        });
        setPendingPin(null);
        setServiceForm(blankServiceForm);
    }

    function startServiceEdit(marker: ServiceMarker) {
        setPendingPin(null);
        setEditingServiceId(marker.id);
        setServiceForm({
            label: marker.label,
            unit: marker.unit,
            quantity: String(marker.quantity),
            unitPrice: formatMoney(String(marker.unit_price)),
            phase: marker.phase,
        });
    }

    function saveServiceEdit() {
        if (!serviceForm.label.trim()) {
            return;
        }

        commit(
            markers.map((marker) =>
                marker.id === editingServiceId && marker.type === 'service'
                    ? {
                          ...marker,
                          label: serviceForm.label,
                          unit: serviceForm.unit,
                          quantity: Number(serviceForm.quantity),
                          unit_price: parsePriceInput(serviceForm.unitPrice),
                          total: formTotal,
                          phase: serviceForm.phase,
                      }
                    : marker,
            ),
        );
        setEditingServiceId(null);
    }

    function cancelServiceEdit() {
        setEditingServiceId(null);
        setPendingPin(null);
    }

    function onFramePointerDown(event: ReactPointerEvent<HTMLDivElement>) {
        if (backgroundState !== 'ready') {
            return;
        }

        setSelectedId(null);

        if (tool === 'select') {
            return;
        }

        const point = pointFrom(event);
        const rounded = { x: roundCoordinate(point.x), y: roundCoordinate(point.y) };

        if (tool === 'badge') {
            place({ id: generateId(), type: 'badge', ...rounded });
            return;
        }

        if (tool === 'text') {
            setTextDraft(rounded);
            setTextInput('');
            return;
        }

        if (tool === 'service') {
            setPendingPin(rounded);
            setServiceForm(blankServiceForm);
            return;
        }

        gesture.current = {
            pointerId: event.pointerId,
            points: appendStrokePoint([], point),
            start: point,
            end: point,
        };
        event.currentTarget.setPointerCapture(event.pointerId);
    }

    function onFramePointerMove(event: ReactPointerEvent<HTMLDivElement>) {
        const current = gesture.current;

        if (!current || current.pointerId !== event.pointerId) {
            return;
        }

        const point = pointFrom(event);
        current.points = appendStrokePoint(current.points, point);
        current.end = point;
        setPreview(drawn(current));
    }

    function onFramePointerUp(event: ReactPointerEvent<HTMLDivElement>) {
        const current = gesture.current;

        if (!current || current.pointerId !== event.pointerId) {
            return;
        }

        gesture.current = null;
        setPreview(null);

        const marker = drawn(current);

        if (!marker) {
            return;
        }

        if (tool === 'stroke') {
            commit([...latest.current, marker]);
        } else {
            place(marker);
        }
    }

    function drawn(current: Gesture): DrawingMarker | null {
        if (tool === 'stroke') {
            return current.points.length < 2
                ? null
                : { id: generateId(), type: 'stroke', points: current.points, ...style };
        }

        if (tool === 'arrow' || tool === 'line' || tool === 'ellipse') {
            return createSegment(tool, current.start, current.end, style, box);
        }

        return null;
    }

    function startDrag(event: ReactPointerEvent, marker: Marker, kind: Drag['kind'], which?: Drag['which']) {
        event.stopPropagation();

        if (event.button !== 0 || drag.current) {
            return;
        }

        event.preventDefault();

        const start = pointFrom(event);
        drag.current = { pointerId: event.pointerId, kind, id: marker.id, which, start, last: start, moved: false };

        if (kind !== 'label') {
            setSelectedId(marker.id);
        }

        remember();

        const move = (moveEvent: PointerEvent) => {
            const active = drag.current;

            if (!active || active.pointerId !== moveEvent.pointerId) {
                return;
            }

            moveEvent.preventDefault();

            const point = pointFrom(moveEvent);
            const previous = active.last;
            active.last = point;
            active.moved ||= hasMoved(active.start, point);

            if (!active.moved) {
                return;
            }

            onChange(
                latest.current.map((object) => {
                    if (object.id !== active.id) {
                        return object;
                    }

                    if (active.kind === 'label' && object.type === 'service') {
                        return { ...object, label_x: roundCoordinate(point.x), label_y: roundCoordinate(point.y) };
                    }

                    if (active.kind === 'endpoint' && (object.type === 'line' || object.type === 'arrow')) {
                        return moveEndpoint(object, active.which ?? 'end', point, box);
                    }

                    return translateMarker(object, point.x - previous.x, point.y - previous.y);
                }),
            );
        };

        const stop = (stopEvent: PointerEvent) => {
            if (drag.current?.pointerId !== stopEvent.pointerId) {
                return;
            }

            drag.current = null;
            window.removeEventListener('pointermove', move);
            window.removeEventListener('pointerup', stop);
            window.removeEventListener('pointercancel', stop);
        };

        window.addEventListener('pointermove', move, { passive: false });
        window.addEventListener('pointerup', stop);
        window.addEventListener('pointercancel', stop);
    }

    function pressService(event: ReactPointerEvent, marker: ServiceMarker, onLabel: boolean) {
        if (onLabel && editingServiceId === marker.id) {
            startDrag(event, marker, 'label');
            return;
        }

        startServiceEdit(marker);
        startDrag(event, marker, 'object');
    }

    const drawings = markers.filter(isDrawing);
    const selectedSegment =
        selected && (selected.type === 'line' || selected.type === 'arrow') ? (selected as SegmentMarker) : null;

    return (
        <div className="space-y-3">
            <p className="text-sm font-bold text-charcoal">Marcação Facial</p>

            <div className="space-y-2">
                <div className="flex items-center justify-between">
                    <button
                        type="button"
                        onClick={undo}
                        className="flex items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-[#C18080]"
                    >
                        <Undo2 aria-hidden="true" className="size-3.5" />
                        Desfazer
                    </button>
                </div>

                <div className="inline-flex max-w-full snap-x snap-mandatory gap-0.5 overflow-x-auto rounded-xl bg-zinc-100 p-0.5">
                    {tools
                        .filter(({ tool: option }) => withServices || option !== 'service')
                        .map(({ tool: option, icon: Icon }) => (
                            <button
                                key={option}
                                type="button"
                                aria-label={toolLabels[option]}
                                aria-pressed={tool === option}
                                onClick={() => selectTool(option)}
                                className={cn(
                                    'flex size-10 shrink-0 snap-start items-center justify-center rounded-lg transition-colors',
                                    tool === option ? 'bg-[#C18080] text-white' : 'text-zinc-400',
                                )}
                            >
                                <Icon aria-hidden="true" className="size-4" />
                            </button>
                        ))}
                </div>

                <div className="space-y-2">
                    {!selected && ['stroke', 'arrow', 'line', 'ellipse'].includes(tool) && (
                        <div className="flex flex-wrap items-center gap-2">
                            <ColorChoice
                                colors={inks}
                                value={style.color}
                                onPick={(color) => setStyle((current) => ({ ...current, color }))}
                            />
                            <WidthChoice
                                value={style.width}
                                onPick={(width) => setStyle((current) => ({ ...current, width }))}
                            />
                        </div>
                    )}

                    {!selected && tool === 'text' && (
                        <div className="space-y-2">
                            <div className="flex flex-wrap items-center gap-2">
                                <ColorChoice
                                    colors={textColors}
                                    value={style.color}
                                    onPick={(color) => setStyle((current) => ({ ...current, color }))}
                                />
                            </div>

                            {textDraft && (
                                <div className="flex items-center gap-2">
                                    <input
                                        type="text"
                                        value={textInput}
                                        onChange={(event) => setTextInput(event.target.value)}
                                        maxLength={120}
                                        aria-label="Novo texto"
                                        placeholder="Ex.: área delicada, avaliar simetria..."
                                        className={cn(inputClasses, 'min-w-0 flex-1')}
                                        autoFocus
                                    />
                                    <button
                                        type="button"
                                        onClick={addText}
                                        disabled={!textInput.trim()}
                                        className="shrink-0 rounded-xl bg-[#C18080] px-3 py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95 disabled:cursor-not-allowed disabled:opacity-50"
                                    >
                                        Adicionar texto
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => setTextDraft(null)}
                                        aria-label="Cancelar"
                                        className="flex size-10 shrink-0 items-center justify-center rounded-xl border border-zinc-200 text-zinc-400 transition-colors hover:bg-zinc-50 hover:text-zinc-600"
                                    >
                                        <X aria-hidden="true" className="size-4" />
                                    </button>
                                </div>
                            )}
                        </div>
                    )}

                    {selected && selected.type !== 'service' && (
                        <div className="flex flex-wrap items-center gap-1.5">
                            {(selected.type === 'text' || isDrawing(selected)) && (
                                <div className="flex items-center gap-1.5">
                                    <span className="text-xs text-zinc-500">Cor</span>
                                    {(selected.type === 'text' ? textColors : inks).map((color) => (
                                        <button
                                            key={color}
                                            type="button"
                                            aria-label={`Cor ${color}`}
                                            onClick={() => restyleSelected({ color })}
                                            style={{ backgroundColor: color }}
                                            className="size-6 rounded-full border-2 border-white shadow-sm transition-all"
                                        />
                                    ))}
                                </div>
                            )}

                            {isDrawing(selected) && (
                                <WidthChoice value={selected.width} onPick={(width) => restyleSelected({ width })} />
                            )}

                            {selected.type === 'text' && (
                                <input
                                    type="text"
                                    value={selected.text}
                                    onChange={(event) => editSelectedText(event.target.value)}
                                    maxLength={120}
                                    aria-label="Texto"
                                    className={cn(inputClasses, 'min-w-0 flex-1')}
                                />
                            )}

                            <button
                                type="button"
                                onClick={deleteSelected}
                                title="Remover esta marcação?"
                                aria-label="Remover esta marcação"
                                className="flex size-10 items-center justify-center rounded-xl border border-zinc-200 text-red-400 transition-colors hover:bg-red-50 hover:text-red-600"
                            >
                                <Trash2 aria-hidden="true" className="size-4" />
                            </button>
                        </div>
                    )}

                    {pendingPin && editingServiceId === null && (
                        <ServiceSheet title="Novo serviço" onClose={cancelServiceEdit}>
                            {catalog.length > 0 && (
                                <>
                                    <div>
                                        <p className="mb-1.5 text-xs text-zinc-500">Selecionar do catálogo</p>
                                        <div className="flex flex-wrap gap-1.5">
                                            {catalog.map((item) => (
                                                <button
                                                    key={item.name}
                                                    type="button"
                                                    onClick={() => selectCatalogItem(item)}
                                                    className="rounded-full border border-zinc-200 px-2.5 py-1 text-xs transition-colors hover:border-[#C18080] hover:text-[#C18080]"
                                                >
                                                    {item.name}
                                                </button>
                                            ))}
                                        </div>
                                    </div>
                                    <div className="border-t border-zinc-100" />
                                </>
                            )}

                            <ServiceFields
                                form={serviceForm}
                                onChange={setServiceForm}
                                phaseColors={phaseColors}
                                total={formTotal}
                                placeholders
                            />

                            <button
                                type="button"
                                onClick={addService}
                                disabled={!serviceForm.label.trim()}
                                className="w-full rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95 disabled:cursor-not-allowed disabled:opacity-50"
                            >
                                Adicionar serviço
                            </button>
                        </ServiceSheet>
                    )}

                    {editingServiceId !== null && (
                        <ServiceSheet title="Editar serviço" onClose={cancelServiceEdit}>
                            <ServiceFields
                                form={serviceForm}
                                onChange={setServiceForm}
                                phaseColors={phaseColors}
                                total={formTotal}
                            />

                            <div className="flex gap-2">
                                <button
                                    type="button"
                                    onClick={saveServiceEdit}
                                    className="flex-1 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95"
                                >
                                    Salvar
                                </button>
                                <button
                                    type="button"
                                    onClick={deleteSelected}
                                    aria-label="Remover serviço"
                                    className="flex size-10 items-center justify-center rounded-xl border border-zinc-200 text-red-400 transition-colors hover:bg-red-50 hover:text-red-600"
                                >
                                    <Trash2 aria-hidden="true" className="size-4" />
                                </button>
                            </div>
                        </ServiceSheet>
                    )}
                </div>

                {withServices && (
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="text-xs text-zinc-500">Fundo:</span>
                        <BackgroundChoice active={!showPhoto || !photoUrl} onPick={() => setShowPhoto(false)}>
                            Modelo padrão
                        </BackgroundChoice>
                        {photoUrl && (
                            <BackgroundChoice active={showPhoto} onPick={() => setShowPhoto(true)}>
                                Foto do paciente
                            </BackgroundChoice>
                        )}
                    </div>
                )}
            </div>

            <div
                ref={frame}
                onPointerDown={onFramePointerDown}
                onPointerMove={onFramePointerMove}
                onPointerUp={onFramePointerUp}
                onPointerCancel={onFramePointerUp}
                className="relative touch-none overflow-hidden rounded-xl border border-[#DBCAC5] bg-zinc-50 select-none"
            >
                <img
                    src={backgroundUrl}
                    onLoad={() => setBackgroundState('ready')}
                    onError={() => setBackgroundState('error')}
                    draggable={false}
                    alt="Marcação facial"
                    className="pointer-events-none block w-full"
                />

                {backgroundState === 'loading' && (
                    <div className="flex min-h-64 items-center justify-center">
                        <svg className="size-6 animate-spin text-zinc-300" fill="none" viewBox="0 0 24 24">
                            <circle
                                className="opacity-25"
                                cx="12"
                                cy="12"
                                r="10"
                                stroke="currentColor"
                                strokeWidth="4"
                            />
                            <path
                                className="opacity-75"
                                fill="currentColor"
                                d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
                            />
                        </svg>
                    </div>
                )}

                {backgroundState === 'error' && (
                    <div className="absolute inset-0 z-40 flex items-center justify-center bg-zinc-50">
                        <p className="px-4 text-center text-sm text-zinc-500">
                            Não foi possível carregar a foto de fundo.
                        </p>
                    </div>
                )}

                {legacyImage?.src && (
                    <img
                        src={legacyImage.src}
                        onClick={(event) => {
                            event.stopPropagation();
                            setSelectedId(legacyImage.id);
                        }}
                        alt=""
                        style={{ zIndex: 0 }}
                        className={cn(
                            'absolute inset-0 size-full cursor-pointer object-cover',
                            selectedId === legacyImage.id && 'ring-4 ring-[#C18080] ring-inset',
                        )}
                    />
                )}

                {drawings.map((marker) => (
                    <svg
                        key={marker.id}
                        className="pointer-events-none absolute inset-0 size-full"
                        viewBox={`0 0 ${box.width} ${box.height}`}
                        style={{ zIndex: layer(marker.id) }}
                    >
                        <DrawingPath
                            marker={marker}
                            box={box}
                            selected={selectedId === marker.id}
                            onPointerDown={(event) => startDrag(event, marker, 'object')}
                        />
                    </svg>
                ))}

                {preview && (
                    <svg
                        className="pointer-events-none absolute inset-0 z-[400] size-full"
                        viewBox={`0 0 ${box.width} ${box.height}`}
                    >
                        <DrawingPath marker={preview} box={box} />
                    </svg>
                )}

                {selectedSegment &&
                    (['start', 'end'] as const).map((which) => (
                        <button
                            key={which}
                            type="button"
                            aria-label={which === 'start' ? 'Mover início' : 'Mover fim'}
                            onPointerDown={(event) => startDrag(event, selectedSegment, 'endpoint', which)}
                            style={{
                                left: `${which === 'start' ? selectedSegment.x1 : selectedSegment.x2}%`,
                                top: `${which === 'start' ? selectedSegment.y1 : selectedSegment.y2}%`,
                            }}
                            className="absolute z-40 flex size-8 -translate-x-1/2 -translate-y-1/2 touch-none items-center justify-center"
                        >
                            <span className="size-3 rounded-full border-2 border-[#C18080] bg-white shadow" />
                        </button>
                    ))}

                {markers.map((marker) =>
                    marker.type === 'text' ? (
                        <button
                            key={marker.id}
                            type="button"
                            onPointerDown={(event) => startDrag(event, marker, 'object')}
                            style={{
                                left: `${marker.x}%`,
                                top: `${marker.y}%`,
                                borderColor: marker.color,
                                transform: 'translate(-50%, -50%)',
                                zIndex: layer(marker.id),
                            }}
                            className={cn(
                                'absolute max-w-[14rem] touch-none rounded-lg border-2 bg-[#FFF9F4] px-3 py-1.5 text-left text-[11px] leading-snug font-semibold whitespace-normal text-[#3F3333] transition-transform active:scale-95',
                                selectedId === marker.id && 'ring-2 ring-[#C18080]/60 ring-offset-1',
                            )}
                        >
                            {marker.text}
                        </button>
                    ) : marker.type === 'badge' ? (
                        <button
                            key={marker.id}
                            type="button"
                            aria-label={`Passo ${badges.get(marker.id)}`}
                            onPointerDown={(event) => startDrag(event, marker, 'object')}
                            style={{
                                left: `${marker.x}%`,
                                top: `${marker.y}%`,
                                transform: 'translate(-50%, -50%)',
                                zIndex: layer(marker.id),
                            }}
                            className="absolute flex size-8 touch-none items-center justify-center"
                        >
                            <span
                                className={cn(
                                    'flex size-6 items-center justify-center rounded-md bg-[#2C2C2C] text-[10px] leading-none font-bold text-white',
                                    selectedId === marker.id && 'ring-2 ring-white ring-offset-2 ring-offset-[#2C2C2C]',
                                )}
                            >
                                {badges.get(marker.id)}
                            </span>
                        </button>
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
                            stroke={markerColor(marker)}
                            strokeWidth="2"
                            strokeLinecap="round"
                        />
                    </svg>
                ))}

                {services.map((marker) => (
                    <button
                        key={`label-${marker.id}`}
                        type="button"
                        onPointerDown={(event) => pressService(event, marker, true)}
                        style={{
                            left: `${marker.label_x}%`,
                            top: `${marker.label_y}%`,
                            backgroundColor: markerColor(marker),
                            border: '1.5px solid rgba(255,255,255,0.95)',
                            boxShadow: '0 3px 10px rgba(44,44,44,0.26)',
                            transform: 'translate(-50%, -50%)',
                            zIndex: layer(marker.id),
                        }}
                        className={cn(
                            'absolute z-20 max-w-[13rem] cursor-grab touch-none rounded-lg px-2.5 py-1 text-left text-[11px] leading-tight font-semibold whitespace-normal text-white transition-transform active:scale-95',
                            editingServiceId === marker.id && 'ring-2 ring-[#2C2C2C]/50 ring-offset-1',
                        )}
                    >
                        {marker.label}
                    </button>
                ))}

                {services.map((marker) => (
                    <button
                        key={`anchor-${marker.id}`}
                        type="button"
                        aria-label={`Serviço ${marker.label}`}
                        onPointerDown={(event) => pressService(event, marker, false)}
                        style={{
                            left: `${marker.x}%`,
                            top: `${marker.y}%`,
                            backgroundColor: markerColor(marker),
                            border: '2px solid white',
                            boxShadow: '0 2px 8px rgba(44,44,44,0.36), 0 0 0 1px rgba(44,44,44,0.12)',
                            transform: 'translate(-50%, -50%)',
                            zIndex: layer(marker.id),
                        }}
                        className={cn(
                            'absolute z-30 flex size-8 cursor-grab touch-none items-center justify-center rounded-full text-xs font-bold text-white transition-transform hover:scale-110 active:scale-95',
                            editingServiceId === marker.id && 'ring-2 ring-[#2C2C2C]/60 ring-offset-2',
                        )}
                    >
                        {marker.phase}
                    </button>
                ))}

                {pendingPin && (
                    <div
                        style={{
                            position: 'absolute',
                            left: `${pendingPin.x}%`,
                            top: `${pendingPin.y}%`,
                            transform: 'translate(-50%, -50%)',
                            zIndex: 40,
                        }}
                    >
                        <div className="size-8 animate-pulse rounded-full border-2 border-white bg-[#C18080] shadow-lg" />
                    </div>
                )}

                {hint && !textDraft && (
                    <div className="pointer-events-none absolute inset-x-0 bottom-2 z-50 flex justify-center">
                        <p className="rounded-full bg-white/85 px-3 py-1 text-xs text-zinc-600 shadow-sm">{hint}</p>
                    </div>
                )}
            </div>

            {services.length > 0 && (
                <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                    <div className="flex items-center justify-between px-4 pt-4 pb-2">
                        <p className="text-sm font-medium text-charcoal">Resumo do orçamento</p>
                        <span className="text-xs text-zinc-400">{services.length} marcações</span>
                    </div>

                    {phases.map((phase) => {
                        const inPhase = services.filter((marker) => marker.phase === phase);

                        if (inPhase.length === 0) {
                            return null;
                        }

                        return (
                            <div key={phase} className="px-4 pb-3">
                                <div className="mb-1.5 flex items-center gap-2">
                                    <div
                                        style={{ backgroundColor: phaseColors[phase] }}
                                        className="size-2.5 shrink-0 rounded-full"
                                    />
                                    <span className="text-xs font-semibold text-zinc-600">Fase {phase}</span>
                                    <span className="ml-auto text-xs font-bold text-zinc-700">
                                        {formatCurrency(serviceTotal(markers, phase))}
                                    </span>
                                </div>
                                <div className="space-y-1 pl-4">
                                    {inPhase.map((marker) => (
                                        <div
                                            key={marker.id}
                                            className="flex items-center justify-between gap-3 text-xs text-zinc-500"
                                        >
                                            <span className="min-w-0 truncate">
                                                {marker.label} × {formatQuantity(marker.quantity)}{' '}
                                                {formatUnit(marker.quantity, marker.unit)}
                                            </span>
                                            <span className="shrink-0 font-medium text-zinc-700">
                                                {formatCurrency(marker.total)}
                                            </span>
                                        </div>
                                    ))}
                                </div>
                            </div>
                        );
                    })}

                    <div className="flex items-center justify-between border-t border-zinc-100 px-4 py-3">
                        <span className="text-sm font-semibold text-charcoal">Total geral</span>
                        <span className="text-base font-bold text-[#C18080]">
                            {formatCurrency(serviceTotal(markers))}
                        </span>
                    </div>
                </div>
            )}
        </div>
    );
}

function DrawingPath({
    marker,
    box,
    selected = false,
    onPointerDown,
}: {
    marker: DrawingMarker;
    box: Box;
    selected?: boolean;
    onPointerDown?: (event: ReactPointerEvent<SVGPathElement>) => void;
}) {
    const path = svgPathFor(marker, box);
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
            {selected && (
                <path
                    d={path}
                    stroke="#C18080"
                    strokeOpacity="0.4"
                    strokeWidth={thickness + 6}
                    fill="none"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                />
            )}
            <path
                d={path}
                stroke={marker.color}
                strokeWidth={thickness}
                fill="none"
                strokeLinecap="round"
                strokeLinejoin="round"
            />
            {head && <polygon points={head.map((point) => `${point.x},${point.y}`).join(' ')} fill={marker.color} />}
            {onPointerDown && (
                <path
                    d={path}
                    fill="none"
                    stroke="transparent"
                    strokeWidth={Math.max(16, thickness + 12)}
                    pointerEvents="stroke"
                    onPointerDown={onPointerDown}
                />
            )}
        </>
    );
}

function ColorChoice({ colors, value, onPick }: { colors: string[]; value: string; onPick: (color: string) => void }) {
    return (
        <>
            <span className="text-xs text-zinc-500">Cor</span>
            {colors.map((color) => (
                <button
                    key={color}
                    type="button"
                    aria-label={`Cor ${color}`}
                    aria-pressed={value === color}
                    onClick={() => onPick(color)}
                    style={{ backgroundColor: color }}
                    className={cn(
                        'size-5 rounded-full transition-all',
                        value === color
                            ? 'scale-110 ring-2 ring-zinc-400 ring-offset-1'
                            : 'opacity-60 hover:opacity-100',
                    )}
                />
            ))}
        </>
    );
}

function WidthChoice({ value, onPick }: { value: number; onPick: (width: number) => void }) {
    return (
        <div className="flex items-center gap-1">
            {[
                [LINE_WIDTH_THIN, 'Fino'],
                [LINE_WIDTH_THICK, 'Grosso'],
            ].map(([width, label]) => (
                <button
                    key={width}
                    type="button"
                    onClick={() => onPick(Number(width))}
                    className={cn(
                        'rounded px-2 py-0.5 text-xs font-medium transition-colors',
                        value === width ? 'bg-zinc-200 text-zinc-700' : 'text-zinc-400 hover:text-zinc-600',
                    )}
                >
                    {label}
                </button>
            ))}
        </div>
    );
}

function BackgroundChoice({ active, onPick, children }: { active: boolean; onPick: () => void; children: ReactNode }) {
    return (
        <button
            type="button"
            onClick={onPick}
            className={cn(
                'rounded-lg px-2.5 py-1 text-xs font-medium transition-colors',
                active ? 'bg-[#C18080] text-white' : 'bg-zinc-100 text-zinc-500 hover:bg-zinc-200',
            )}
        >
            {children}
        </button>
    );
}

function ServiceSheet({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
    return (
        <div className="space-y-4 rounded-2xl border border-[#DBCAC5] bg-white p-4 shadow-sm">
            <div className="flex items-center justify-between">
                <p className="text-sm font-semibold text-charcoal">{title}</p>
                <button
                    type="button"
                    onClick={onClose}
                    aria-label="Fechar"
                    className="text-zinc-400 hover:text-zinc-600"
                >
                    <X aria-hidden="true" className="size-4" />
                </button>
            </div>
            {children}
        </div>
    );
}

function ServiceFields({
    form,
    onChange,
    phaseColors,
    total,
    placeholders = false,
}: {
    form: ServiceForm;
    onChange: (update: (form: ServiceForm) => ServiceForm) => void;
    phaseColors: Record<number, string>;
    total: number;
    placeholders?: boolean;
}) {
    const set = (field: keyof ServiceForm, value: string | number) =>
        onChange((current) => ({ ...current, [field]: value }));

    return (
        <>
            <div className="grid grid-cols-2 gap-3">
                <div className="col-span-2">
                    <label htmlFor="service-label" className="mb-1 block text-xs font-medium text-zinc-600">
                        Serviço
                    </label>
                    <input
                        id="service-label"
                        type="text"
                        value={form.label}
                        onChange={(event) => set('label', event.target.value)}
                        placeholder={placeholders ? 'Nome do serviço...' : undefined}
                        className={inputClasses}
                    />
                </div>
                <div>
                    <label htmlFor="service-unit" className="mb-1 block text-xs font-medium text-zinc-600">
                        Unidade
                    </label>
                    <input
                        id="service-unit"
                        type="text"
                        value={form.unit}
                        onChange={(event) => set('unit', event.target.value)}
                        placeholder={placeholders ? 'ml, unidade...' : undefined}
                        className={inputClasses}
                    />
                </div>
                <div>
                    <label htmlFor="service-quantity" className="mb-1 block text-xs font-medium text-zinc-600">
                        Quantidade
                    </label>
                    <input
                        id="service-quantity"
                        type="number"
                        min="1"
                        step="0.5"
                        value={form.quantity}
                        onChange={(event) => set('quantity', event.target.value)}
                        className={inputClasses}
                    />
                </div>
                <div>
                    <label htmlFor="service-price" className="mb-1 block text-xs font-medium text-zinc-600">
                        Preço unit. (R$)
                    </label>
                    <input
                        id="service-price"
                        type="text"
                        inputMode="numeric"
                        value={form.unitPrice}
                        onChange={(event) => set('unitPrice', formatMoney(event.target.value))}
                        placeholder="0,00"
                        className={inputClasses}
                    />
                </div>
                <div>
                    <span className="mb-1 block text-xs font-medium text-zinc-600">Fase</span>
                    <div className="flex gap-1.5">
                        {phases.map((phase) => (
                            <button
                                key={phase}
                                type="button"
                                aria-pressed={form.phase === phase}
                                onClick={() => set('phase', phase)}
                                style={
                                    form.phase === phase
                                        ? {
                                              backgroundColor: phaseColors[phase],
                                              color: 'white',
                                              borderColor: phaseColors[phase],
                                          }
                                        : undefined
                                }
                                className="flex-1 rounded-lg border border-zinc-200 py-1.5 text-xs font-medium transition-all"
                            >
                                {phase}
                            </button>
                        ))}
                    </div>
                </div>
            </div>

            <div className="flex items-center justify-between rounded-lg bg-zinc-50 px-3 py-2">
                <span className="text-xs text-zinc-500">Total deste ponto</span>
                <span className="text-sm font-bold text-[#C18080]">{formatCurrency(total)}</span>
            </div>
        </>
    );
}
