import { useEffect, useRef, useState } from 'react';

/*
 * The PHP app's `calendar-drag.js`. A mouse drags once it moves past a few
 * pixels; a finger has to hold still on the block first, so a quick swipe
 * still scrolls the grid. Blocks and drop zones are found through data
 * attributes, as in the Blade grid:
 *
 * - `data-draggable-appointment`, `data-day`, `data-start-time` and
 *   `data-duration-minutes` on each block that can move;
 * - `data-drop-zone` (`time`, `all-day` or `day`) and `data-drop-day` on
 *   whatever takes a drop.
 */

const SNAP_MINUTES = 15;
const LAST_START_MINUTE = 1425;
const MINIMUM_PREVIEW_MINUTES = 30;
const MOUSE_SLOP_PX = 4;
const LONG_PRESS_MS = 350;
const TOUCH_SLOP_PX = 8;
const EDGE_PX = 32;
const EDGE_SCROLL_STEP_PX = 12;

type DropZone = 'time' | 'all-day' | 'day';

interface DropTarget {
    zone: DropZone;
    day: string;
    minute: number | null;
}

export interface MovePayload {
    scheduledOn: string;
    startsAt: string | null;
    keepTime: boolean;
}

export interface DragPreview {
    top: number;
    left: number;
    width: number;
    height: number;
    label: string;
}

interface Press {
    pointerId: number;
    pointerType: string;
    startX: number;
    startY: number;
    lastX: number;
    lastY: number;
    startedAt: number;
    block: HTMLElement;
    appointmentId: number;
    day: string;
    time: string | null;
    durationMinutes: number;
    grabOffset: number;
}

export type MoveAppointment = (appointmentId: number, payload: MovePayload) => Promise<unknown>;

function snapMinute(minute: number) {
    const snapped = Math.round(minute / SNAP_MINUTES) * SNAP_MINUTES;

    return Math.max(0, Math.min(LAST_START_MINUTE, snapped));
}

function formatTime(minute: number) {
    return `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;
}

function pointerMinute(pointerY: number, columnTop: number, minutePx: number, grabOffset: number) {
    return snapMinute((pointerY - columnTop) / minutePx - grabOffset);
}

/** Where on the block it was grabbed, so the block doesn't jump under the pointer. */
function grabOffsetMinutes(pointerY: number, blockTop: number, minutePx: number, startTime: string | null) {
    if (!startTime) {
        return 0;
    }

    return Math.max(0, (pointerY - blockTop) / minutePx);
}

function pressOutcome(pointerType: string, elapsedMs: number, distancePx: number) {
    if (pointerType === 'mouse') {
        return distancePx > MOUSE_SLOP_PX ? 'drag' : 'pending';
    }

    if (distancePx > TOUCH_SLOP_PX) {
        return 'scroll';
    }

    return elapsedMs >= LONG_PRESS_MS ? 'drag' : 'pending';
}

function edgeScrollDelta(x: number, y: number, rect: DOMRect) {
    let dx = 0;
    let dy = 0;

    if (y - rect.top <= EDGE_PX) {
        dy = -EDGE_SCROLL_STEP_PX;
    } else if (rect.bottom - y <= EDGE_PX) {
        dy = EDGE_SCROLL_STEP_PX;
    }

    if (x - rect.left <= EDGE_PX) {
        dx = -EDGE_SCROLL_STEP_PX;
    } else if (rect.right - x <= EDGE_PX) {
        dx = EDGE_SCROLL_STEP_PX;
    }

    return { dx, dy };
}

function movePayload({ zone, day, minute }: DropTarget): MovePayload {
    return {
        scheduledOn: day,
        startsAt: zone === 'time' && minute !== null ? formatTime(minute) : null,
        keepTime: zone === 'day',
    };
}

function isUnchanged(press: Press, payload: MovePayload) {
    if (payload.keepTime) {
        return payload.scheduledOn === press.day;
    }

    return payload.scheduledOn === press.day && payload.startsAt === press.time;
}

/**
 * Lets the blocks inside the returned `ref` be dragged to another slot, and
 * calls `onMove` with where they were dropped. The caller renders `preview`
 * with {@link DragGhost}.
 */
export function useCalendarDrag<T extends HTMLElement>(minutePx: number, onMove: MoveAppointment) {
    const ref = useRef<T>(null);
    const move = useRef(onMove);
    const [preview, setPreview] = useState<DragPreview | null>(null);

    useEffect(() => {
        move.current = onMove;
    }, [onMove]);

    useEffect(() => {
        const root = ref.current;

        if (!root) {
            return;
        }

        let press: Press | null = null;
        let active = false;
        let saving = false;
        let suppressClick = false;
        let target: DropTarget | null = null;
        let dropActive: HTMLElement | null = null;
        let edgeScrollFrame: number | null = null;
        let longPressTimer: ReturnType<typeof setTimeout> | null = null;

        const clearDropActive = () => {
            dropActive?.removeAttribute('data-drop-active');
            dropActive = null;
        };

        const reset = () => {
            if (longPressTimer) {
                clearTimeout(longPressTimer);
                longPressTimer = null;
            }

            if (edgeScrollFrame) {
                cancelAnimationFrame(edgeScrollFrame);
                edgeScrollFrame = null;
            }

            window.removeEventListener('pointermove', onPointerMove);
            window.removeEventListener('pointerup', onPointerUp);
            window.removeEventListener('pointercancel', onPointerCancel);

            press?.block.removeAttribute('data-dragging');
            clearDropActive();
            setPreview(null);
            press = null;
            target = null;
            active = false;
        };

        const updateTarget = (x: number, y: number) => {
            clearDropActive();

            const zone = document
                .elementsFromPoint(x, y)
                .find(
                    (element): element is HTMLElement => element instanceof HTMLElement && !!element.dataset.dropZone,
                );

            if (!zone || !press) {
                target = null;
                setPreview(null);

                return;
            }

            const day = zone.dataset.dropDay ?? '';

            if (zone.dataset.dropZone === 'time') {
                const rect = zone.getBoundingClientRect();
                const minute = pointerMinute(y, rect.top, minutePx, press.grabOffset);

                setPreview({
                    top: rect.top + minute * minutePx,
                    left: rect.left + 2,
                    width: rect.width - 4,
                    height: Math.max(press.durationMinutes, MINIMUM_PREVIEW_MINUTES) * minutePx,
                    label: formatTime(minute),
                });
                target = { zone: 'time', day, minute };

                return;
            }

            zone.setAttribute('data-drop-active', '');
            dropActive = zone;
            setPreview(null);
            target = { zone: zone.dataset.dropZone as DropZone, day, minute: null };
        };

        const startEdgeScrollLoop = () => {
            const scroller = root.closest<HTMLElement>('[data-calendar-scroll]');

            if (!scroller) {
                return;
            }

            const step = () => {
                if (!active || !press) {
                    return;
                }

                const { dx, dy } = edgeScrollDelta(press.lastX, press.lastY, scroller.getBoundingClientRect());

                if (dx !== 0 || dy !== 0) {
                    scroller.scrollBy(dx, dy);
                    updateTarget(press.lastX, press.lastY);
                }

                edgeScrollFrame = requestAnimationFrame(step);
            };

            edgeScrollFrame = requestAnimationFrame(step);
        };

        const activate = () => {
            if (!press) {
                return;
            }

            active = true;
            press.block.setAttribute('data-dragging', '');
            press.block.setPointerCapture?.(press.pointerId);
            startEdgeScrollLoop();
        };

        function onPointerMove(event: PointerEvent) {
            if (!press || event.pointerId !== press.pointerId) {
                return;
            }

            press.lastX = event.clientX;
            press.lastY = event.clientY;

            if (!active) {
                const outcome = pressOutcome(
                    press.pointerType,
                    performance.now() - press.startedAt,
                    Math.hypot(event.clientX - press.startX, event.clientY - press.startY),
                );

                if (outcome === 'drag') {
                    activate();
                } else if (outcome === 'scroll') {
                    reset();
                }

                return;
            }

            updateTarget(event.clientX, event.clientY);
        }

        async function onPointerUp(event: PointerEvent) {
            if (!press || event.pointerId !== press.pointerId) {
                return;
            }

            if (!active) {
                reset();

                return;
            }

            suppressClick = true;
            setTimeout(() => {
                suppressClick = false;
            }, 0);

            const payload = target ? movePayload(target) : null;

            if (!payload || isUnchanged(press, payload)) {
                reset();

                return;
            }

            const appointmentId = press.appointmentId;
            saving = true;

            try {
                await move.current(appointmentId, payload);
            } finally {
                saving = false;
                reset();
            }
        }

        function onPointerCancel(event: PointerEvent) {
            if (press && event.pointerId === press.pointerId) {
                reset();
            }
        }

        const onPointerDown = (event: PointerEvent) => {
            if (event.button !== 0 || saving || press || !(event.target instanceof Element)) {
                return;
            }

            const block = event.target.closest<HTMLElement>('[data-draggable-appointment]');

            if (!block) {
                return;
            }

            const startTime = block.dataset.startTime || null;

            press = {
                pointerId: event.pointerId,
                pointerType: event.pointerType,
                startX: event.clientX,
                startY: event.clientY,
                lastX: event.clientX,
                lastY: event.clientY,
                startedAt: performance.now(),
                block,
                appointmentId: Number(block.dataset.draggableAppointment),
                day: block.dataset.day ?? '',
                time: startTime,
                durationMinutes: Number(block.dataset.durationMinutes),
                grabOffset: grabOffsetMinutes(event.clientY, block.getBoundingClientRect().top, minutePx, startTime),
            };

            window.addEventListener('pointermove', onPointerMove);
            window.addEventListener('pointerup', onPointerUp);
            window.addEventListener('pointercancel', onPointerCancel);

            if (event.pointerType !== 'mouse') {
                longPressTimer = setTimeout(() => {
                    if (!press) {
                        return;
                    }

                    const distance = Math.hypot(press.lastX - press.startX, press.lastY - press.startY);

                    if (pressOutcome(press.pointerType, LONG_PRESS_MS, distance) === 'drag') {
                        activate();
                        navigator.vibrate?.(10);
                    }
                }, LONG_PRESS_MS);
            }
        };

        const onClickCapture = (event: MouseEvent) => {
            if (suppressClick) {
                event.preventDefault();
                event.stopPropagation();
            }
        };

        const onTouchMove = (event: TouchEvent) => {
            if (active) {
                event.preventDefault();
            }
        };

        const onContextMenu = (event: MouseEvent) => {
            if (event.target instanceof Element && event.target.closest('[data-draggable-appointment]')) {
                event.preventDefault();
            }
        };

        root.addEventListener('pointerdown', onPointerDown);
        root.addEventListener('click', onClickCapture, true);
        root.addEventListener('touchmove', onTouchMove, { passive: false });
        root.addEventListener('contextmenu', onContextMenu);

        return () => {
            reset();
            root.removeEventListener('pointerdown', onPointerDown);
            root.removeEventListener('click', onClickCapture, true);
            root.removeEventListener('touchmove', onTouchMove);
            root.removeEventListener('contextmenu', onContextMenu);
        };
    }, [minutePx]);

    return { ref, preview };
}

/** The dashed outline that follows the pointer over the time grid. */
export function DragGhost({ preview }: { preview: DragPreview | null }) {
    if (!preview) {
        return null;
    }

    return (
        <div
            className="pointer-events-none fixed z-50 rounded-md border-2 border-dashed border-[#C18080] bg-[#FAF5F5]/90 px-1 text-[10px] font-semibold text-[#C18080]"
            style={{ top: preview.top, left: preview.left, width: preview.width, height: preview.height }}
        >
            {preview.label}
        </div>
    );
}

/** The classes a block that can be dragged wears, as in the Blade grid. */
export const draggableClasses = 'select-none [-webkit-touch-callout:none] data-[dragging]:opacity-40';

/** The ring a "Sem horário" cell or a 30-day cell shows while a block hovers it. */
export const dropActiveClasses =
    'data-[drop-active]:ring-2 data-[drop-active]:ring-[#C18080] data-[drop-active]:ring-inset';
