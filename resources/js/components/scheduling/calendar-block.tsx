import { Link } from '@inertiajs/react';
import { ClockIcon } from 'lucide-react';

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

/** The PHP `ProcedureCategory::eventColor()` classes. */
const returnColors: Record<string, string> = {
    toxina_botulinica: 'bg-purple-500 text-white',
    bio_stimulator: 'bg-emerald-500 text-white',
    lips_filling: 'bg-rose-500 text-white',
    facial_filling: 'bg-pink-500 text-white',
    skinbooster: 'bg-sky-500 text-white',
    microagulhamento: 'bg-teal-500 text-white',
    pdo_liso: 'bg-indigo-500 text-white',
    pdo_farpado: 'bg-violet-500 text-white',
    peel: 'bg-amber-500 text-white',
    laser: 'bg-orange-500 text-white',
    melasma: 'bg-fuchsia-500 text-white',
    lipo_enzimatica: 'bg-cyan-500 text-white',
    other: 'bg-zinc-500 text-white',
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

/** A projected return, linking to the patient it belongs to. */
export function ReturnBlock({ entry }: { entry: ReturnEntry }) {
    return (
        <Link
            href={`/patients/${entry.patientId}`}
            className={cn(
                'block rounded-md px-1 py-1 opacity-70 transition-all hover:opacity-90 active:scale-95',
                returnColor(entry.category),
            )}
        >
            <p className="truncate text-[10px] leading-tight font-semibold">{entry.patientName}</p>
            <p className="truncate text-[9px] leading-tight opacity-75">{entry.categoryLabel}</p>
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
