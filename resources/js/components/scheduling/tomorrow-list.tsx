import { AppointmentCard, type AppointmentCardData } from '@/components/scheduling/appointment-card';

export interface NextAgendaDay {
    heading: string;
    isTomorrow: boolean;
    appointments: AppointmentCardData[];
}

/** The Livewire `scheduling.tomorrow-list`: the next day with an active visit, ready for confirmations. */
export function TomorrowList({
    nextDay,
    onEdit,
}: {
    nextDay: NextAgendaDay;
    onEdit?: (appointmentId: number) => void;
}) {
    return (
        <section
            data-next-day-appointments
            className="w-full overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm sm:max-w-3xl"
        >
            <div className="flex items-center justify-between gap-3 border-b border-zinc-100 bg-zinc-50/60 px-4 py-2.5">
                <h3 className="text-[10px] font-semibold tracking-wider text-zinc-500 uppercase">{nextDay.heading}</h3>
                <span className="text-[10px] font-semibold text-zinc-400">{nextDay.appointments.length}</span>
            </div>

            {nextDay.appointments.map((appointment) => (
                <AppointmentCard key={appointment.id} appointment={appointment} context="tomorrow" onEdit={onEdit} />
            ))}
        </section>
    );
}
