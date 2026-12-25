import { Link } from '@inertiajs/react';
import { ClockIcon, RotateCcwIcon } from 'lucide-react';

import { cn } from '@/lib/utils';

export interface Placement {
    top: number;
    height: number;
    column: number;
    columns: number;
}

export interface AppointmentEntry {
    type: 'appointment';
    id: number;
    patientId: number;
    patientName: string;
    time: string | null;
    durationMinutes: number;
    placement: Placement | null;
    draggable: boolean;
}

export interface ReturnEntry {
    type: 'return';
    patientId: number;
    patientName: string;
    category: string;
    categoryLabel: string;
}

/** A Google event awaiting its patient; untimed ones carry no placement. */
export interface SlotEntry {
    type: 'slot';
    id: number;
    title: string;
    time: string | null;
    durationMinutes: number;
    placement: Placement | null;
}

export type CalendarEntry = AppointmentEntry | SlotEntry | ReturnEntry;

export interface CalendarDay {
    date: string;
    dayLabel: string;
    dayNumber: number;
    heading: string;
    isToday: boolean;
    isWeekend: boolean;
    inRange: boolean;
    entries: CalendarEntry[];
}

/** The PHP `ProcedureCategory::eventColor()` hues, as the tint of a return's icon. */
const returnColors: Record<string, string> = {
    toxina_botulinica: 'text-purple-500',
    bio_stimulator: 'text-emerald-500',
    lips_filling: 'text-rose-500',
    facial_filling: 'text-pink-500',
    skinbooster: 'text-sky-500',
    microagulhamento: 'text-teal-500',
    pdo_liso: 'text-indigo-500',
    pdo_farpado: 'text-violet-500',
    peel: 'text-amber-500',
    laser: 'text-orange-500',
    melasma: 'text-fuchsia-500',
    lipo_enzimatica: 'text-cyan-500',
    other: 'text-zinc-500',
};

export function returnColor(category: string) {
    return returnColors[category] ?? returnColors.other;
}

/**
 * The Livewire `x-scheduling.calendar-block`. Opening the appointment for
 * editing belongs to the appointment form, so the click is the caller's.
 */
export function CalendarBlock({
    appointment,
    onOpen,
    className,
}: {
    appointment: AppointmentEntry;
    onOpen?: (appointment: AppointmentEntry) => void;
    className?: string;
}) {
    return (
        <button
            type="button"
            onClick={() => onOpen?.(appointment)}
            data-appointment={appointment.id}
            className={cn(
                'block w-full rounded-md border border-l-4 border-zinc-200 border-l-[#C18080] bg-white px-1 py-1 text-left',
                className,
            )}
        >
            <div className="flex items-center gap-1">
                <ClockIcon className="size-3 shrink-0 text-zinc-400" />
                <p className="text-[9px] leading-tight text-zinc-400">{appointment.time ?? 'Sem horário'}</p>
            </div>
            <p className="truncate text-[10px] leading-tight font-semibold">{appointment.patientName}</p>
        </button>
    );
}

/**
 * A projected return, linking to the patient it belongs to. Nothing is booked
 * yet, so it reads as a note on the day rather than a block like the visits.
 */
export function ReturnBlock({ entry }: { entry: ReturnEntry }) {
    return (
        <Link
            href={`/patients/${entry.patientId}`}
            title={`Retorno previsto: ${entry.patientName}, ${entry.categoryLabel}`}
            className="block rounded-md px-1 py-0.5 text-zinc-500 transition-all hover:bg-zinc-100 active:scale-95"
        >
            <div className="flex items-center gap-1">
                <RotateCcwIcon className={cn('size-2.5 shrink-0', returnColor(entry.category))} />
                <p className="truncate text-[10px] leading-tight">{entry.patientName}</p>
            </div>
            <p className="truncate text-[9px] leading-tight">Retorno · {entry.categoryLabel}</p>
        </Link>
    );
}

/** The dashed "A vincular" block of a Google event, opening the link form. */
export function SlotBlock({ slot, onOpen }: { slot: SlotEntry; onOpen?: (slot: SlotEntry) => void }) {
    return (
        <button
            type="button"
            onClick={() => onOpen?.(slot)}
            data-unlinked-slot={slot.id}
            className="block w-full rounded-md border border-dashed border-zinc-300 bg-zinc-50 px-1 py-1 text-left transition-all hover:bg-zinc-100 active:scale-95"
        >
            <p className="truncate text-[10px] leading-tight font-semibold text-zinc-500">A vincular</p>
            <p className="truncate text-[9px] leading-tight text-zinc-400">{slot.title}</p>
        </button>
    );
}

export function EntryBlock({
    entry,
    onOpenAppointment,
    onOpenSlot,
}: {
    entry: CalendarEntry;
    onOpenAppointment?: (appointment: AppointmentEntry) => void;
    onOpenSlot?: (slot: SlotEntry) => void;
}) {
    switch (entry.type) {
        case 'appointment':
            return <CalendarBlock appointment={entry} onOpen={onOpenAppointment} />;
        case 'slot':
            return <SlotBlock slot={entry} onOpen={onOpenSlot} />;
        default:
            return <ReturnBlock entry={entry} />;
    }
}

/** The data attributes the agenda drag reads off a block that can move. */
export function draggableAttributes(appointment: AppointmentEntry, day: string) {
    if (!appointment.draggable) {
        return {};
    }

    return {
        'data-draggable-appointment': appointment.id,
        'data-day': day,
        'data-start-time': appointment.time ?? undefined,
        'data-duration-minutes': appointment.durationMinutes,
    };
}

export function entryKey(entry: CalendarEntry) {
    return entry.type === 'return' ? `return-${entry.patientId}-${entry.category}` : `${entry.type}-${entry.id}`;
}
