import { Link, usePage } from '@inertiajs/react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';

import { AppointmentCard, type AppointmentCardData } from '@/components/scheduling/appointment-card';
import { FieldError } from '@/components/form';
import { GoogleCalendarBanner, type GoogleCalendarBannerState } from '@/components/scheduling/google-calendar-banner';
import type { UnlinkedSlot } from '@/components/scheduling/link-google-slot-form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/lib/utils';

interface Placement {
    top: number;
    height: number;
    column: number;
    columns: number;
}

/** A visit or a Google event awaiting its patient, placed on the timeline. */
export type TimedEntry = Placement &
    ({ type: 'appointment'; appointment: AppointmentCardData } | { type: 'slot'; slot: UnlinkedSlot });

export interface AgendaDay {
    label: string;
    date: string;
    dateLabel: string;
    weekdayLabel: string;
    offset: number;
    isToday: boolean;
    nowMinute: number | null;
    nowLabel: string | null;
    initialScrollMinute: number;
    timed: TimedEntry[];
    allDay: AppointmentCardData[];
    allDaySlots: UnlinkedSlot[];
}

const MINUTE_PX = 0.6;
const HOURS = Array.from({ length: 24 }, (_, hour) => hour);
const dayUrl = (offset: number) => (offset === 0 ? '/inicio' : `/inicio?dia=${offset}`);
const at = (minutes: number) => `calc(var(--minute-px) * ${minutes})`;

/** The Livewire `scheduling.today-agenda` panel at the top of the dashboard. */
export function TodayAgenda({
    agenda,
    googleCalendar,
    onEdit,
    onLinkSlot,
}: {
    agenda: AgendaDay;
    googleCalendar: GoogleCalendarBannerState;
    onEdit?: (appointmentId: number) => void;
    onLinkSlot?: (slot: UnlinkedSlot) => void;
}) {
    const errors = usePage<{ errors: Record<string, string> }>().props.errors;
    const [openId, setOpenId] = useState<number | null>(null);
    // The dialog follows the reloaded agenda, so a card action shows its new state in place.
    const open =
        [
            ...agenda.timed.flatMap((entry) => (entry.type === 'appointment' ? [entry.appointment] : [])),
            ...agenda.allDay,
        ].find((appointment) => appointment.id === openId) ?? null;
    const viewport = useRef<HTMLDivElement>(null);
    const isEmpty = agenda.timed.length === 0 && agenda.allDay.length === 0 && agenda.allDaySlots.length === 0;

    useEffect(() => {
        if (viewport.current) {
            viewport.current.scrollTop = agenda.initialScrollMinute * MINUTE_PX;
        }
    }, [agenda.date, agenda.initialScrollMinute]);

    return (
        <div className="space-y-5" data-tour="dashboard-today-agenda">
            <div className="space-y-2">
                <FieldError>{errors.google_calendar}</FieldError>
                <GoogleCalendarBanner state={googleCalendar} />
            </div>

            <section
                data-agenda-panel
                className="w-full overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm sm:max-w-3xl"
            >
                <div className="space-y-3 border-b border-zinc-100 px-4 py-3 sm:px-5">
                    <div className="min-w-0">
                        <p className="text-xs font-semibold tracking-[0.16em] text-[#A15F5F] uppercase">
                            {agenda.label}
                        </p>
                        <h2 className="mt-1 font-serif text-xl leading-tight font-semibold text-charcoal sm:text-2xl">
                            {agenda.dateLabel}
                        </h2>
                        <p className="mt-1 text-xs font-medium text-zinc-500">{agenda.weekdayLabel}</p>
                    </div>

                    <div
                        className="inline-flex overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-xs"
                        role="group"
                        aria-label="Navegação entre dias"
                    >
                        <Link
                            href={dayUrl(agenda.offset - 1)}
                            preserveScroll
                            aria-label="Dia anterior"
                            className="inline-flex size-9 items-center justify-center text-zinc-500 transition-colors hover:bg-rose-quartz active:scale-95"
                        >
                            <ChevronLeft className="size-5" />
                        </Link>
                        <Link
                            href={dayUrl(0)}
                            preserveScroll
                            aria-current={agenda.isToday ? 'date' : 'false'}
                            className={cn(
                                'inline-flex h-9 items-center border-x border-zinc-200 px-3 text-sm font-semibold transition-colors',
                                agenda.isToday ? 'bg-rose-quartz text-[#8A4B4B]' : 'text-charcoal hover:bg-rose-quartz',
                            )}
                        >
                            Hoje
                        </Link>
                        <Link
                            href={dayUrl(agenda.offset + 1)}
                            preserveScroll
                            aria-label="Próximo dia"
                            className="inline-flex size-9 items-center justify-center text-zinc-500 transition-colors hover:bg-rose-quartz active:scale-95"
                        >
                            <ChevronRight className="size-5" />
                        </Link>
                    </div>
                </div>

                <div data-agenda-section="day" data-day-appointments>
                    <div className="grid grid-cols-[3.75rem_minmax(0,1fr)] border-b border-zinc-100 bg-zinc-50/70">
                        <div className="flex items-center justify-end px-2 py-2 text-right text-[10px] font-semibold tracking-wide text-zinc-400 uppercase">
                            Dia inteiro
                        </div>
                        <div data-all-day-lane className="min-h-10 border-l border-zinc-100 p-1">
                            {(agenda.allDay.length > 0 || agenda.allDaySlots.length > 0) && (
                                <div className="flex flex-wrap gap-1.5">
                                    {agenda.allDay.map((appointment) => (
                                        <button
                                            key={appointment.id}
                                            type="button"
                                            onClick={() => setOpenId(appointment.id)}
                                            className="inline-flex min-h-8 max-w-full items-center gap-2 rounded-lg border border-[#EFD6D6] bg-rose-quartz px-3 text-left text-xs font-semibold text-[#7A4444] transition-colors hover:bg-[#F4E1E1]"
                                        >
                                            <span className="size-2 shrink-0 rounded-full bg-[#C18080]" />
                                            <span className="truncate">
                                                {appointment.patientName} · {appointment.title}
                                            </span>
                                        </button>
                                    ))}
                                    {agenda.allDaySlots.map((slot) => (
                                        <button
                                            key={`slot-${slot.id}`}
                                            type="button"
                                            onClick={() => onLinkSlot?.(slot)}
                                            className="inline-flex min-h-8 max-w-full items-center gap-2 rounded-lg border border-dashed border-zinc-300 bg-white px-3 text-left text-xs font-semibold text-zinc-500 transition-colors hover:bg-zinc-50"
                                        >
                                            <span className="truncate">A vincular · {slot.title}</span>
                                        </button>
                                    ))}
                                </div>
                            )}
                        </div>
                    </div>

                    <div className="relative">
                        <div
                            ref={viewport}
                            data-today-time-grid
                            data-scroll-locked={isEmpty}
                            className={cn(
                                'relative h-64 sm:h-72',
                                isEmpty ? 'touch-none overflow-hidden' : 'overflow-y-auto overscroll-contain',
                            )}
                            style={{ '--minute-px': `${MINUTE_PX}px` } as CSSProperties}
                        >
                            <div className="grid grid-cols-[3.75rem_minmax(0,1fr)]">
                                <div className="relative bg-white" style={{ height: at(1440) }}>
                                    {HOURS.map((hour) => (
                                        <span
                                            key={hour}
                                            className={cn(
                                                'absolute right-2 text-[10px] font-semibold text-zinc-400 tabular-nums',
                                                hour > 0 && '-translate-y-1/2',
                                            )}
                                            style={{ top: at(hour * 60) }}
                                        >
                                            {`${String(hour).padStart(2, '0')}:00`}
                                        </span>
                                    ))}
                                </div>

                                <div
                                    data-day-timeline={agenda.date}
                                    className="relative border-l border-zinc-100"
                                    style={{
                                        height: at(1440),
                                        backgroundImage:
                                            'repeating-linear-gradient(to bottom, var(--color-zinc-100), var(--color-zinc-100) 1px, transparent 1px, transparent calc(var(--minute-px) * 60)), repeating-linear-gradient(to bottom, var(--color-zinc-50), var(--color-zinc-50) 1px, transparent 1px, transparent calc(var(--minute-px) * 30))',
                                    }}
                                >
                                    {agenda.nowMinute !== null && agenda.nowLabel !== null && (
                                        <NowLine
                                            key={`${agenda.date}-${agenda.nowMinute}`}
                                            minute={agenda.nowMinute}
                                            label={agenda.nowLabel}
                                        />
                                    )}

                                    {agenda.timed.map((entry) => (
                                        <div
                                            key={`${entry.type}-${entry.type === 'slot' ? entry.slot.id : entry.appointment.id}`}
                                            data-timeline-entry={`${entry.type}-${entry.type === 'slot' ? entry.slot.id : entry.appointment.id}`}
                                            className="absolute z-10 px-0.5"
                                            style={{
                                                top: at(entry.top),
                                                height: at(entry.height),
                                                left: `calc(100% * ${entry.column} / ${entry.columns})`,
                                                width: `calc(100% / ${entry.columns})`,
                                            }}
                                        >
                                            {entry.type === 'slot' ? (
                                                <button
                                                    type="button"
                                                    onClick={() => onLinkSlot?.(entry.slot)}
                                                    className="flex h-full w-full flex-col overflow-hidden rounded-lg border border-dashed border-zinc-300 bg-zinc-50 px-2 py-1 text-left transition-colors hover:bg-zinc-100"
                                                >
                                                    <span className="text-[10px] font-semibold text-zinc-400 tabular-nums">
                                                        {entry.slot.time} · A vincular
                                                    </span>
                                                    <span className="truncate text-xs font-semibold text-zinc-600">
                                                        {entry.slot.title}
                                                    </span>
                                                </button>
                                            ) : (
                                                <button
                                                    type="button"
                                                    onClick={() => setOpenId(entry.appointment.id)}
                                                    className="flex h-full w-full flex-col overflow-hidden rounded-lg border border-l-4 border-[#EFD6D6] border-l-[#C18080] bg-rose-quartz px-2 py-1 text-left shadow-sm transition-colors hover:bg-[#F4E1E1]"
                                                >
                                                    <span className="text-[10px] font-semibold text-[#A15F5F] tabular-nums">
                                                        {entry.appointment.time} · {entry.appointment.durationMinutes}{' '}
                                                        min
                                                    </span>
                                                    <span className="truncate text-xs font-semibold text-charcoal">
                                                        {entry.appointment.patientName} · {entry.appointment.title}
                                                    </span>
                                                </button>
                                            )}
                                        </div>
                                    ))}
                                </div>
                            </div>
                        </div>

                        {isEmpty && (
                            <div
                                data-agenda-empty
                                className="pointer-events-none absolute inset-0 z-30 flex items-center justify-center px-4"
                            >
                                <div className="rounded-full border border-dashed border-zinc-200 bg-white/95 px-4 py-2 text-center shadow-sm">
                                    <p className="text-sm font-medium text-zinc-500">
                                        Nenhum horário reservado neste dia
                                    </p>
                                </div>
                            </div>
                        )}
                    </div>
                </div>

                <Dialog open={open !== null} onOpenChange={(isOpen) => !isOpen && setOpenId(null)}>
                    <DialogContent className="w-full gap-0 overflow-hidden rounded-2xl p-0 sm:max-w-xl">
                        <DialogTitle className="sr-only">{open?.patientName}</DialogTitle>
                        {open && (
                            <AppointmentCard
                                appointment={open}
                                context="today-modal"
                                onEdit={
                                    onEdit &&
                                    ((appointmentId) => {
                                        setOpenId(null);
                                        onEdit(appointmentId);
                                    })
                                }
                            />
                        )}
                    </DialogContent>
                </Dialog>
            </section>
        </div>
    );
}

/** Today's red line, nudged down every minute while the page stays open. */
function NowLine({ minute, label }: { minute: number; label: string }) {
    const [current, setCurrent] = useState(minute);

    useEffect(() => {
        const timer = setInterval(() => setCurrent((value) => Math.min(value + 1, 1439)), 60_000);

        return () => clearInterval(timer);
    }, []);

    return (
        <div
            data-now-minute={minute}
            aria-label={`Agora, ${label}`}
            className="pointer-events-none absolute inset-x-0 z-20 h-0.5 bg-[#C18080]"
            style={{ top: at(current) }}
        >
            <span className="absolute right-full -top-2.5 mr-1 rounded-full bg-[#C18080] px-1.5 py-0.5 text-[10px] font-bold text-white tabular-nums">
                {label}
            </span>
            <span className="absolute -top-[3px] -left-1 size-2 rounded-full bg-[#C18080]" />
        </div>
    );
}
