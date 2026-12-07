import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';

import { cn } from '@/lib/utils';

import { CalendarBlock, EntryBlock, SlotBlock, draggableAttributes, entryKey } from './calendar-block';
import type { AppointmentEntry, CalendarDay, SlotEntry } from './calendar-block';
import { DragGhost, draggableClasses, dropActiveClasses, useCalendarDrag } from './calendar-drag';
import type { MoveAppointment } from './calendar-drag';

export const PIXELS_PER_MINUTE = 0.8;
const ALL_DAY_VISIBLE_ENTRIES = 2;
const HOURS = Array.from({ length: 24 }, (_, hour) => hour);

const columns = 'grid grid-cols-[3rem_repeat(7,minmax(4.5rem,1fr))]';

/** `14:30`, the half-hour slot a tap at `offsetY` lands in. */
function slotTime(offsetY: number) {
    const minute = Math.min(Math.floor(offsetY / (PIXELS_PER_MINUTE * 30)) * 30, 1410);

    return `${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}`;
}

/**
 * The Livewire `x-scheduling.week-time-grid`: seven day columns on a 24-hour
 * timeline, with a "Sem horário" row on top for untimed visits and returns.
 */
export function WeekTimeGrid({
    days,
    nowMinute,
    initialScrollMinute,
    onShowDay,
    onOpenAppointment,
    onOpenSlot,
    onPickSlot,
    onMove,
}: {
    days: CalendarDay[];
    nowMinute: number | null;
    initialScrollMinute: number;
    onShowDay: (day: CalendarDay) => void;
    onOpenAppointment?: (appointment: AppointmentEntry) => void;
    /** Opens the link form for a Google event awaiting its patient. */
    onOpenSlot?: (slot: SlotEntry) => void;
    onPickSlot?: (date: string, startsAt: string) => void;
    onMove: MoveAppointment;
}) {
    const scroller = useRef<HTMLDivElement>(null);
    const minute = useNowMinute(nowMinute);
    const drag = useCalendarDrag<HTMLDivElement>(PIXELS_PER_MINUTE, onMove);

    useEffect(() => {
        const element = scroller.current;

        if (!element) {
            return;
        }

        element.scrollTop = initialScrollMinute * PIXELS_PER_MINUTE;

        const today = element.querySelector<HTMLElement>('[data-today-column]');
        const hours = element.querySelector<HTMLElement>('[data-hour-column]');

        if (today && hours && element.scrollWidth > element.clientWidth) {
            element.scrollLeft = Math.max(0, today.offsetLeft - hours.offsetWidth);
        }
    }, [days[0]?.date, initialScrollMinute]);

    return (
        <div
            ref={scroller}
            data-calendar-scroll
            className="relative h-[min(42rem,calc(100dvh-17rem))] min-h-80 overflow-auto"
            style={{ '--minute-px': `${PIXELS_PER_MINUTE}px` } as CSSProperties}
        >
            <div ref={drag.ref} className="min-w-[34.5rem]">
                <div className="sticky top-0 z-20 border-b border-zinc-100 bg-white">
                    <div className={columns}>
                        <div className="sticky left-0 z-30 bg-white" />
                        {days.map((day) => (
                            <DayHeader key={day.date} day={day} />
                        ))}
                    </div>

                    <div className={columns}>
                        <div className="sticky left-0 z-30 flex items-center justify-center bg-white text-center text-[10px] leading-tight font-semibold text-zinc-400">
                            Sem horário
                        </div>
                        {days.map((day) => {
                            const allDay = day.entries.filter(
                                (entry) => entry.type === 'return' || entry.placement === null,
                            );
                            const overflow = allDay.length - ALL_DAY_VISIBLE_ENTRIES;

                            return (
                                <div
                                    key={day.date}
                                    className={cn('min-h-10 space-y-1 border-l border-zinc-100 p-1', dropActiveClasses)}
                                    data-drop-zone="all-day"
                                    data-drop-day={day.date}
                                >
                                    {allDay.slice(0, ALL_DAY_VISIBLE_ENTRIES).map((entry) =>
                                        entry.type === 'appointment' && entry.draggable ? (
                                            <div
                                                key={entryKey(entry)}
                                                className={draggableClasses}
                                                {...draggableAttributes(entry, day.date)}
                                            >
                                                <CalendarBlock appointment={entry} onOpen={onOpenAppointment} />
                                            </div>
                                        ) : (
                                            <EntryBlock
                                                key={entryKey(entry)}
                                                entry={entry}
                                                onOpenAppointment={onOpenAppointment}
                                                onOpenSlot={onOpenSlot}
                                            />
                                        ),
                                    )}
                                    {overflow > 0 && (
                                        <button
                                            type="button"
                                            onClick={() => onShowDay(day)}
                                            className="w-full text-left text-[10px] font-semibold text-[#C18080]"
                                        >
                                            +{overflow} mais
                                        </button>
                                    )}
                                </div>
                            );
                        })}
                    </div>
                </div>

                <div className={columns}>
                    <div
                        data-hour-column
                        className="relative sticky left-0 z-10 bg-white"
                        style={{ height: 'calc(var(--minute-px) * 1440)' }}
                    >
                        {HOURS.map((hour) => (
                            <span
                                key={hour}
                                className={cn(
                                    'absolute right-1 text-[10px] font-semibold text-zinc-400',
                                    hour > 0 && '-translate-y-1/2',
                                )}
                                style={{ top: `calc(var(--minute-px) * ${hour * 60})` }}
                            >
                                {`${String(hour).padStart(2, '0')}:00`}
                            </span>
                        ))}
                    </div>

                    {days.map((day) => (
                        <div
                            key={day.date}
                            data-week-column={day.date}
                            data-drop-zone="time"
                            data-drop-day={day.date}
                            data-today-column={day.isToday || undefined}
                            className="relative border-l border-zinc-100"
                            style={{
                                height: 'calc(var(--minute-px) * 1440)',
                                backgroundImage:
                                    'repeating-linear-gradient(to bottom, var(--color-zinc-100), var(--color-zinc-100) 1px, transparent 1px, transparent calc(var(--minute-px) * 60)), repeating-linear-gradient(to bottom, var(--color-zinc-50), var(--color-zinc-50) 1px, transparent 1px, transparent calc(var(--minute-px) * 30))',
                            }}
                            onClick={(event) => {
                                if (event.target === event.currentTarget) {
                                    onPickSlot?.(day.date, slotTime(event.nativeEvent.offsetY));
                                }
                            }}
                        >
                            {minute !== null && day.isToday && (
                                <div
                                    data-now-minute={minute}
                                    aria-hidden="true"
                                    className="pointer-events-none absolute inset-x-0 z-10 h-0.5 bg-[#C18080]"
                                    style={{ top: `calc(var(--minute-px) * ${minute})` }}
                                >
                                    <div className="absolute -top-[3px] -left-1 size-2 rounded-full bg-[#C18080]" />
                                </div>
                            )}

                            {day.entries.map((entry) =>
                                entry.type === 'slot' && entry.placement ? (
                                    <div
                                        key={entryKey(entry)}
                                        className="absolute px-0.5 [&>button]:h-full [&>button]:overflow-hidden"
                                        style={{
                                            top: `calc(var(--minute-px) * ${entry.placement.top})`,
                                            height: `calc(var(--minute-px) * ${entry.placement.height})`,
                                            left: `calc(100% * ${entry.placement.column} / ${entry.placement.columns})`,
                                            width: `calc(100% / ${entry.placement.columns})`,
                                        }}
                                        data-start-minute={entry.placement.top}
                                        data-duration-minutes={entry.durationMinutes}
                                    >
                                        <SlotBlock slot={entry} onOpen={onOpenSlot} />
                                    </div>
                                ) : entry.type === 'appointment' && entry.placement ? (
                                    <div
                                        key={entryKey(entry)}
                                        className={cn(
                                            'absolute px-0.5 [&>button]:h-full [&>button]:overflow-hidden',
                                            entry.draggable && draggableClasses,
                                        )}
                                        style={{
                                            top: `calc(var(--minute-px) * ${entry.placement.top})`,
                                            height: `calc(var(--minute-px) * ${entry.placement.height})`,
                                            left: `calc(100% * ${entry.placement.column} / ${entry.placement.columns})`,
                                            width: `calc(100% / ${entry.placement.columns})`,
                                        }}
                                        data-start-minute={entry.placement.top}
                                        data-duration-minutes={entry.durationMinutes}
                                        {...draggableAttributes(entry, day.date)}
                                    >
                                        <CalendarBlock appointment={entry} onOpen={onOpenAppointment} />
                                    </div>
                                ) : null,
                            )}
                        </div>
                    ))}
                </div>

                <DragGhost preview={drag.preview} />
            </div>
        </div>
    );
}

export function DayHeader({ day, className }: { day: CalendarDay; className?: string }) {
    return (
        <div
            data-day-header={day.date}
            className={cn('px-1 py-2.5 text-center', day.isWeekend && 'bg-zinc-100/60', className)}
        >
            <p
                className={cn(
                    'text-[10px] font-semibold tracking-wider uppercase',
                    day.inRange ? 'text-zinc-400' : 'text-zinc-200',
                )}
            >
                {day.dayLabel}
            </p>
            <div
                className={cn(
                    'mx-auto mt-1 flex size-7 items-center justify-center rounded-full',
                    day.isToday ? 'bg-[#C18080] text-white' : day.inRange ? 'text-charcoal' : 'text-zinc-200',
                )}
            >
                <span className="text-sm leading-none font-semibold">{day.dayNumber}</span>
            </div>
        </div>
    );
}

/** The minute the now line sits at, moving on every minute like the PHP timer. */
function useNowMinute(nowMinute: number | null) {
    const [minute, setMinute] = useState(nowMinute);

    useEffect(() => {
        setMinute(nowMinute);

        if (nowMinute === null) {
            return;
        }

        const timer = setInterval(() => setMinute((current) => Math.min((current ?? 0) + 1, 1439)), 60_000);

        return () => clearInterval(timer);
    }, [nowMinute]);

    return minute;
}
