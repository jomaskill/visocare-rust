/**
 * The marking pad's geometry, mirroring the Livewire app's
 * `face-marking-engine.js` and `face-marker-model.js`. The server cleans
 * every list again with `support::face_markers`, so these numbers only
 * decide what the professional sees while drawing.
 */

export const DEFAULT_MARKER_COLOR = '#C18080';
export const LINE_WIDTH_THIN = 2;
export const LINE_WIDTH_THICK = 5;

const REFERENCE_PAD_WIDTH = 360;
const ARROW_HEAD_LENGTH_FACTOR = 4;
const ARROW_HEAD_ANGLE_DEGREES = 28;
const DRAG_MOVE_THRESHOLD = 0.6;

export type Tool = 'select' | 'stroke' | 'text' | 'arrow' | 'line' | 'ellipse' | 'badge' | 'service';

export interface Point {
    x: number;
    y: number;
}

export interface Box {
    width: number;
    height: number;
}

export interface Style {
    color: string;
    width: number;
}

export interface ServiceMarker {
    id: string;
    type: 'service';
    x: number;
    y: number;
    label_x: number;
    label_y: number;
    label: string;
    unit: string;
    quantity: number;
    unit_price: number;
    total: number;
    phase: number;
}

export interface TextMarker {
    id: string;
    type: 'text';
    x: number;
    y: number;
    text: string;
    color: string;
}

export interface BadgeMarker {
    id: string;
    type: 'badge';
    x: number;
    y: number;
}

export interface SegmentMarker {
    id: string;
    type: 'line' | 'arrow' | 'ellipse';
    x1: number;
    y1: number;
    x2: number;
    y2: number;
    color: string;
    width: number;
}

export interface StrokeMarker {
    id: string;
    type: 'stroke';
    points: [number, number][];
    color: string;
    width: number;
}

/**
 * A procedure's old raster drawing, mounted as a full-frame base layer. The
 * server keeps its bytes, so `src` is stripped before the list is sent back.
 */
export interface ImageMarker {
    id: string;
    type: 'image';
    src?: string;
}

export type Marker = ServiceMarker | TextMarker | BadgeMarker | SegmentMarker | StrokeMarker | ImageMarker;

export type DrawingMarker = SegmentMarker | StrokeMarker;

export const toolLabels: Record<Tool, string> = {
    select: 'Selecionar',
    stroke: 'Desenhar',
    text: 'Texto',
    arrow: 'Seta',
    line: 'Linha',
    ellipse: 'Elipse',
    badge: 'Numerar passo',
    service: 'Serviço',
};

const hints: Partial<Record<Tool, string>> = {
    stroke: 'Toque e arraste para desenhar',
    arrow: 'Toque e arraste para desenhar uma seta',
    line: 'Toque e arraste para desenhar uma linha',
    ellipse: 'Toque e arraste para desenhar uma elipse',
    badge: 'Toque para numerar',
    text: 'Toque para adicionar texto',
};

export function hintFor(tool: Tool) {
    return hints[tool] ?? '';
}

export function isDrawing(marker: Marker): marker is DrawingMarker {
    return ['stroke', 'line', 'arrow', 'ellipse'].includes(marker.type);
}

export function clampPercentage(value: number) {
    return Math.max(0, Math.min(100, Number.isFinite(value) ? value : 0));
}

/** Every stored coordinate's final shape: within the image, two decimals. */
export function roundCoordinate(value: number) {
    return Math.round(clampPercentage(value) * 100) / 100;
}

export function generateId() {
    return `marker_${Date.now()}_${Math.floor(Math.random() * 1000)}`;
}

export function toPixels(point: Point, box: Box): Point {
    return { x: (point.x / 100) * box.width, y: (point.y / 100) * box.height };
}

function toPercent(point: Point, box: Box): Point {
    return {
        x: box.width === 0 ? 0 : (point.x / box.width) * 100,
        y: box.height === 0 ? 0 : (point.y / box.height) * 100,
    };
}

export function strokeThicknessPx(width: number, boxWidth: number) {
    return (width * boxWidth) / REFERENCE_PAD_WIDTH;
}

/** Where an undragged service label sits: pushed off its anchor, back toward the centre near the edges. */
export function defaultLabelPosition(x: number, y: number): Point {
    return {
        x: clampPercentage(x > 76 ? x - 12 : x + 12),
        y: clampPercentage(y > 82 ? y - 10 : y + 10),
    };
}

export function arrowHeadPolygon(start: Point, end: Point, thickness: number): Point[] {
    const angle = Math.atan2(end.y - start.y, end.x - start.x);
    const headLength = ARROW_HEAD_LENGTH_FACTOR * thickness;
    const halfAngle = (ARROW_HEAD_ANGLE_DEGREES * Math.PI) / 180;

    return [
        end,
        { x: end.x - headLength * Math.cos(angle - halfAngle), y: end.y - headLength * Math.sin(angle - halfAngle) },
        { x: end.x - headLength * Math.cos(angle + halfAngle), y: end.y - headLength * Math.sin(angle + halfAngle) },
    ];
}

function px(value: number) {
    return Number(value.toFixed(2)).toString();
}

/** The SVG path for a drawn object, in the pad's pixel space. */
export function svgPathFor(marker: DrawingMarker, box: Box) {
    if (marker.type === 'stroke') {
        return marker.points
            .map(([x, y], index) => {
                const point = toPixels({ x, y }, box);

                return `${index === 0 ? 'M' : 'L'} ${px(point.x)} ${px(point.y)}`;
            })
            .join(' ');
    }

    const start = toPixels({ x: marker.x1, y: marker.y1 }, box);
    const end = toPixels({ x: marker.x2, y: marker.y2 }, box);

    if (marker.type === 'ellipse') {
        const cx = (start.x + end.x) / 2;
        const cy = (start.y + end.y) / 2;
        const rx = Math.abs(end.x - start.x) / 2;
        const ry = Math.abs(end.y - start.y) / 2;

        return (
            `M ${px(cx - rx)} ${px(cy)} A ${px(rx)} ${px(ry)} 0 1 0 ${px(cx + rx)} ${px(cy)} ` +
            `A ${px(rx)} ${px(ry)} 0 1 0 ${px(cx - rx)} ${px(cy)}`
        );
    }

    if (marker.type === 'arrow') {
        const headLength = ARROW_HEAD_LENGTH_FACTOR * strokeThicknessPx(marker.width, box.width);
        const angle = Math.atan2(end.y - start.y, end.x - start.x);
        const shaftEnd = { x: end.x - headLength * Math.cos(angle), y: end.y - headLength * Math.sin(angle) };

        return `M ${px(start.x)} ${px(start.y)} L ${px(shaftEnd.x)} ${px(shaftEnd.y)}`;
    }

    return `M ${px(start.x)} ${px(start.y)} L ${px(end.x)} ${px(end.y)}`;
}

/** Snaps a segment's direction to the nearest 15°, keeping its length. */
function snapToAngle(start: Point, end: Point, stepDegrees = 15): Point {
    const length = Math.hypot(end.x - start.x, end.y - start.y);
    const step = (stepDegrees * Math.PI) / 180;
    const angle = Math.round(Math.atan2(end.y - start.y, end.x - start.x) / step) * step;

    return { x: start.x + length * Math.cos(angle), y: start.y + length * Math.sin(angle) };
}

/** The line, arrow or ellipse a drag from `start` to `end` places, or `null` when it would be flat. */
export function createSegment(
    tool: SegmentMarker['type'],
    start: Point,
    end: Point,
    style: Style,
    box: Box,
): SegmentMarker | null {
    if (tool === 'ellipse') {
        const [x1, y1, x2, y2] = [start.x, start.y, end.x, end.y].map(roundCoordinate);
        const [left, right] = [Math.min(x1, x2), Math.max(x1, x2)];
        const [top, bottom] = [Math.min(y1, y2), Math.max(y1, y2)];

        if (left === right || top === bottom) {
            return null;
        }

        return { id: generateId(), type: tool, x1: left, y1: top, x2: right, y2: bottom, ...style };
    }

    const snapped = toPercent(snapToAngle(toPixels(start, box), toPixels(end, box)), box);
    const [x1, y1, x2, y2] = [start.x, start.y, snapped.x, snapped.y].map(roundCoordinate);

    if (x1 === x2 && y1 === y2) {
        return null;
    }

    return { id: generateId(), type: tool, x1, y1, x2, y2, ...style };
}

/** Adds a point to a freehand stroke, skipping moves under 0.3%. */
export function appendStrokePoint(points: [number, number][], point: Point): [number, number][] {
    const x = roundCoordinate(point.x);
    const y = roundCoordinate(point.y);
    const last = points[points.length - 1];

    if (last && Math.hypot(x - last[0], y - last[1]) < 0.3) {
        return points;
    }

    return [...points, [x, y]];
}

export function translateMarker(marker: Marker, dx: number, dy: number): Marker {
    switch (marker.type) {
        case 'image':
            return marker;
        case 'line':
        case 'arrow':
        case 'ellipse':
            return {
                ...marker,
                x1: clampPercentage(marker.x1 + dx),
                y1: clampPercentage(marker.y1 + dy),
                x2: clampPercentage(marker.x2 + dx),
                y2: clampPercentage(marker.y2 + dy),
            };
        case 'stroke':
            return {
                ...marker,
                points: marker.points.map(([x, y]) => [clampPercentage(x + dx), clampPercentage(y + dy)]),
            };
        case 'service':
            return {
                ...marker,
                x: clampPercentage(marker.x + dx),
                y: clampPercentage(marker.y + dy),
                label_x: clampPercentage(marker.label_x + dx),
                label_y: clampPercentage(marker.label_y + dy),
            };
        default:
            return { ...marker, x: clampPercentage(marker.x + dx), y: clampPercentage(marker.y + dy) };
    }
}

/** Drags one end of a line or arrow, snapped to 15° around the other end. */
export function moveEndpoint(marker: SegmentMarker, which: 'start' | 'end', point: Point, box: Box): SegmentMarker {
    const other = which === 'start' ? { x: marker.x2, y: marker.y2 } : { x: marker.x1, y: marker.y1 };
    const snapped = toPercent(snapToAngle(toPixels(other, box), toPixels(point, box)), box);

    return which === 'start'
        ? { ...marker, x1: roundCoordinate(snapped.x), y1: roundCoordinate(snapped.y) }
        : { ...marker, x2: roundCoordinate(snapped.x), y2: roundCoordinate(snapped.y) };
}

export function hasMoved(start: Point, point: Point) {
    return Math.hypot(point.x - start.x, point.y - start.y) >= DRAG_MOVE_THRESHOLD;
}

/** Whether a service label was dragged more than 3% from its anchor, which draws a leader line. */
export function hasLabelOffset(marker: ServiceMarker) {
    return Math.hypot(marker.label_x - marker.x, marker.label_y - marker.y) > 3;
}

/** A badge's number is its order among the badges, so removing one renumbers the rest. */
export function badgeNumbers(markers: Marker[]) {
    const numbers = new Map<string, number>();

    markers.filter((marker) => marker.type === 'badge').forEach((marker, index) => numbers.set(marker.id, index + 1));

    return numbers;
}

/** `R$ 1.234,56` from centavos. */
export function formatCurrency(cents: number) {
    return (
        'R$ ' +
        (Number(cents || 0) / 100).toLocaleString('pt-BR', { minimumFractionDigits: 2, maximumFractionDigits: 2 })
    );
}

export function formatQuantity(quantity: number) {
    return Number(quantity).toLocaleString('pt-BR', { maximumFractionDigits: 2 });
}

/** The unit agreeing with its quantity, as `unit_label` in `face_markers.rs` prints it to the patient. */
export function formatUnit(quantity: number, unit: string) {
    if (quantity < 2 || !/^\p{L}{3,}$/u.test(unit)) {
        return unit;
    }

    return /(s|ç|i)ão$/.test(unit) ? unit.replace(/ão$/, 'ões') : unit.replace(/([aeo])$/, '$1s');
}

/** Centavos from the BRL input's `1.234,56`. */
export function parsePriceInput(value: string) {
    return Math.round(parseFloat(String(value).replace(/\./g, '').replace(',', '.')) * 100) || 0;
}

/** The list as it goes back to the server: an image is only its id, never its bytes. */
export function serializeForWire(markers: Marker[]): Marker[] {
    return markers.map((marker) => (marker.type === 'image' ? { id: marker.id, type: 'image' } : marker));
}

export function serviceTotal(markers: Marker[], phase?: number) {
    return markers
        .filter((marker): marker is ServiceMarker => marker.type === 'service')
        .filter((marker) => phase === undefined || marker.phase === phase)
        .reduce((sum, marker) => sum + Number(marker.total || 0), 0);
}
