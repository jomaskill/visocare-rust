import { router } from '@inertiajs/react';
import { CalendarDaysIcon, ChevronLeftIcon, ChevronRightIcon, PlusIcon } from 'lucide-react';
import { Fragment, useCallback, useState } from 'react';
import { toast } from 'sonner';

import { DayDetail, type DayDetailData } from '@/components/dashboard/day-detail';
import {
    AppointmentForm,
    type AppointmentFormTarget,
    openAppointmentForEditing,
} from '@/components/scheduling/appointment-form';
import { CalendarBlock, EntryBlock, draggableAttributes, entryKey } from '@/components/scheduling/calendar-block';
import type { AppointmentEntry, CalendarDay, SlotEntry } from '@/components/scheduling/calendar-block';
import { DragGhost, draggableClasses, dropActiveClasses, useCalendarDrag } from '@/components/scheduling/calendar-drag';
import type { MoveAppointment } from '@/components/scheduling/calendar-drag';
import { GoogleCalendarBanner, type GoogleCalendarBannerState } from '@/components/scheduling/google-calendar-banner';
import { LinkGoogleSlotForm, type UnlinkedSlot } from '@/components/scheduling/link-google-slot-form';
import { DayHeader, PIXELS_PER_MINUTE, WeekTimeGrid } from '@/components/scheduling/week-time-grid';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

type CalendarView = 'week' | 'next_30_days';

interface Props {
    view: CalendarView;
    offset: number;
    label: string;
    totalReturns: number;
    isEmpty: boolean;
    weeks: CalendarDay[][];
    nowMinute: number | null;
    initialScrollMinute: number;
    /** The professional's date in Brasília. */
    today: string;
    /** The day whose "+N mais" is open, from `?detalhe=`. */
    dayDetail: DayDetailData | null;
    googleCalendar: GoogleCalendarBannerState;
}

const MONTH_VISIBLE_ENTRIES = 3;
const emptyCopy = 'Nenhum agendamento ou retorno previsto neste período.';

const views: { value: CalendarView; label: string }[] = [
    { value: 'week', label: 'Semana' },
    { value: 'next_30_days', label: 'Próximos 30 dias' },
];

export default function Index({
    view,
    offset,
    label,
    totalReturns,
    isEmpty,
    weeks,
    nowMinute,
    initialScrollMinute,
    today,
    dayDetail,
    googleCalendar,
}: Props) {
    const [booking, setBooking] = useState<AppointmentFormTarget | null>(null);
    const [linking, setLinking] = useState<UnlinkedSlot | null>(null);
    // Each response brings a fresh detail object, so only the one the user
    // closed stays shut while the request dropping `detalhe` is in flight.
    const [dismissed, setDismissed] = useState<DayDetailData | null>(null);

    const move = useCallback<MoveAppointment>(
        (appointmentId, payload) =>
            new Promise((resolve) => {
                router.post(
                    `/appointments/${appointmentId}/moves`,
                    {
                        scheduled_on: payload.scheduledOn,
                        starts_at: payload.startsAt,
                        keep_time: payload.keepTime,
                        view,
                        offset,
                    },
                    {
                        preserveScroll: true,
                        preserveState: true,
                        onError: (errors) =>
                            toast.error(errors.appointment ?? 'Não foi possível mover este agendamento.'),
                        onFinish: resolve,
                    },
                );
            }),
        [view, offset],
    );

    const query = (nextView: CalendarView, nextOffset: number, detalhe?: string) => ({
        view: nextView === 'week' ? undefined : nextView,
        offset: nextOffset || undefined,
        detalhe,
    });

    const visit = (nextView: CalendarView, nextOffset: number) =>
        router.get('/agenda', query(nextView, nextOffset), {
            preserveScroll: true,
            replace: true,
        });

    const showDay = (day: CalendarDay) =>
        router.get('/agenda', query(view, offset, day.date), {
            preserveScroll: true,
            preserveState: true,
            only: ['dayDetail'],
        });

    const closeDay = () => {
        setDismissed(dayDetail);
        router.get('/agenda', query(view, offset), {
            preserveScroll: true,
            preserveState: true,
            replace: true,
            only: ['dayDetail'],
        });
    };

    const bookReturn = (target: AppointmentFormTarget) => {
        closeDay();
        setBooking(target);
    };

    const editAppointment = (appointmentId: number) => openAppointmentForEditing(appointmentId, setBooking);

    const openAppointment = (entry: AppointmentEntry) => editAppointment(entry.id);

    const editFromDay = (appointmentId: number) => {
        closeDay();
        void editAppointment(appointmentId);
    };

    const linkFromDay = (slot: UnlinkedSlot) => {
        closeDay();
        setLinking(slot);
    };

    return (
        <AppLayout current="agenda">
            <div className="mx-auto max-w-4xl space-y-5 pb-6" data-tour-page="agenda">
                <div className="flex items-center justify-between gap-3 px-1">
                    <h1 className="font-serif text-2xl font-semibold text-charcoal">Agenda</h1>
                </div>

                <GoogleCalendarBanner state={googleCalendar} />

                <div className="overflow-hidden rounded-2xl border border-zinc-200 bg-white shadow-sm">
                    <div
                        data-calendar-toolbar
                        data-tour="agenda-toolbar"
                        className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-2 border-b border-zinc-100 p-3 lg:flex lg:gap-3"
                    >
                        <div className="min-w-0 lg:flex-1">
                            <h2
                                aria-live="polite"
                                className="font-serif text-base leading-tight font-semibold text-charcoal"
                            >
                                {label}
                            </h2>
                            {totalReturns > 0 && (
                                <p className="text-xs font-medium text-[#C18080]">
                                    {totalReturns} {totalReturns === 1 ? 'retorno previsto' : 'retornos previstos'}
                                </p>
                            )}
                        </div>

                        <div className="flex overflow-hidden rounded-xl border border-zinc-200 lg:order-3">
                            <button
                                type="button"
                                onClick={() => visit(view, offset - 1)}
                                aria-label="Período anterior"
                                className="inline-flex size-10 items-center justify-center text-zinc-500 hover:bg-[#FAF5F5] active:scale-95"
                            >
                                <ChevronLeftIcon className="size-5" />
                            </button>
                            <button
                                type="button"
                                onClick={() => visit(view, 0)}
                                aria-label="Hoje, voltar ao período atual"
                                className="h-10 border-x border-zinc-200 px-3 text-sm font-medium text-charcoal hover:bg-[#FAF5F5]"
                            >
                                Hoje
                            </button>
                            <button
                                type="button"
                                onClick={() => visit(view, offset + 1)}
                                aria-label="Próximo período"
                                className="inline-flex size-10 items-center justify-center text-zinc-500 hover:bg-[#FAF5F5] active:scale-95"
                            >
                                <ChevronRightIcon className="size-5" />
                            </button>
                        </div>

                        <div
                            role="group"
                            aria-label="Visualização do calendário"
                            className="inline-flex w-fit gap-1 rounded-xl bg-zinc-100 p-1 lg:order-2"
                        >
                            {views.map((option) => (
                                <button
                                    key={option.value}
                                    type="button"
                                    onClick={() => visit(option.value, 0)}
                                    aria-pressed={view === option.value}
                                    className={cn(
                                        'h-8 rounded-lg px-3 text-sm font-medium transition-all',
                                        view === option.value
                                            ? 'bg-[#C18080] text-white shadow-sm'
                                            : 'text-zinc-500 hover:text-charcoal',
                                    )}
                                >
                                    {option.label}
                                </button>
                            ))}
                        </div>

                        <button
                            type="button"
                            onClick={() => setBooking({})}
                            data-tour="agenda-create"
                            className="inline-flex h-10 w-10 items-center justify-center gap-1.5 justify-self-end rounded-xl bg-[#C18080] text-sm font-medium text-white shadow-sm transition-all active:scale-95 sm:w-auto sm:px-4 lg:order-4"
                        >
                            <PlusIcon className="size-5 sm:size-4" />
                            <span className="sr-only sm:not-sr-only">Novo agendamento</span>
                        </button>
                    </div>

                    {view === 'week' ? (
                        <div data-tour="agenda-grid">
                            {isEmpty && (
                                <p className="border-b border-zinc-100 px-3 py-2 text-xs text-zinc-400">{emptyCopy}</p>
                            )}

                            <WeekTimeGrid
                                key={weeks[0]?.[0]?.date}
                                days={weeks[0] ?? []}
                                nowMinute={nowMinute}
                                initialScrollMinute={initialScrollMinute}
                                onShowDay={showDay}
                                onOpenAppointment={openAppointment}
                                onOpenSlot={setLinking}
                                onPickSlot={(scheduledOn, startsAt) => setBooking({ scheduledOn, startsAt })}
                                onMove={move}
                            />
                        </div>
                    ) : (
                        <div data-tour="agenda-grid">
                            <MonthGrid
                                weeks={weeks}
                                onShowDay={showDay}
                                onOpenAppointment={openAppointment}
                                onOpenSlot={setLinking}
                                onMove={move}
                            />

                            {isEmpty && (
                                <div className="flex flex-col items-center gap-2 border-t border-zinc-100 py-10">
                                    <CalendarDaysIcon className="size-8 text-zinc-200" />
                                    <p className="text-sm font-medium text-zinc-400">{emptyCopy}</p>
                                </div>
                            )}
                        </div>
                    )}
                </div>
            </div>

            <DayDetail
                detail={dayDetail}
                open={dayDetail !== null && dayDetail !== dismissed}
                onClose={closeDay}
                onBook={bookReturn}
                onEdit={editFromDay}
                onLinkSlot={linkFromDay}
            />

            <AppointmentForm target={booking} today={today} onClose={() => setBooking(null)} />
            <LinkGoogleSlotForm slot={linking} onClose={() => setLinking(null)} />
        </AppLayout>
    );
}

function MonthGrid({
    weeks,
    onShowDay,
    onOpenAppointment,
    onOpenSlot,
    onMove,
}: {
    weeks: CalendarDay[][];
    onShowDay: (day: CalendarDay) => void;
    onOpenAppointment: (appointment: AppointmentEntry) => void;
    onOpenSlot: (slot: SlotEntry) => void;
    onMove: MoveAppointment;
}) {
    const drag = useCalendarDrag<HTMLDivElement>(PIXELS_PER_MINUTE, onMove);

    return (
        <div className="overflow-x-auto" data-calendar-scroll>
            <div ref={drag.ref} className="min-w-[26rem]">
                {weeks.map((week, index) => (
                    <Fragment key={week[0].date}>
                        {index > 0 && <div className="h-px bg-zinc-100" />}

                        <div className="grid grid-cols-7 bg-zinc-50/60">
                            {week.map((day, column) => (
                                <DayHeader
                                    key={day.date}
                                    day={day}
                                    className={cn(column < 6 && 'border-r border-zinc-100')}
                                />
                            ))}
                        </div>

                        <div className="h-px bg-zinc-100" />

                        <div className="grid grid-cols-7">
                            {week.map((day, column) => {
                                const overflow = day.entries.length - MONTH_VISIBLE_ENTRIES;

                                return (
                                    <div
                                        key={day.date}
                                        className={cn(
                                            'min-h-16 space-y-1 p-1',
                                            column < 6 && 'border-r border-zinc-100',
                                            day.isWeekend && 'bg-zinc-100/40',
                                            !day.inRange && 'opacity-40',
                                            dropActiveClasses,
                                        )}
                                        data-drop-zone={day.inRange ? 'day' : undefined}
                                        data-drop-day={day.inRange ? day.date : undefined}
                                    >
                                        {day.entries.slice(0, MONTH_VISIBLE_ENTRIES).map((entry) =>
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
                    </Fragment>
                ))}

                <DragGhost preview={drag.preview} />
            </div>
        </div>
    );
}
