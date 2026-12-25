import { Link } from '@inertiajs/react';
import { CalendarIcon, RotateCcwIcon } from 'lucide-react';

import { AppointmentCard, type AppointmentCardData } from '@/components/scheduling/appointment-card';
import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';
import { returnColor, type ReturnEntry } from '@/components/scheduling/calendar-block';
import { UnlinkedSlotCard, type UnlinkedSlot } from '@/components/scheduling/link-google-slot-form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/lib/utils';

export interface DayDetailData {
    date: string;
    /** `Quinta, 17/09` or `Amanhã, 17/09`. */
    heading: string;
    appointments: AppointmentCardData[];
    unlinkedSlots: UnlinkedSlot[];
    returns: ReturnEntry[];
}

/**
 * The calendar's "+N mais" modal (`Dashboard::openDayDetail`): every visit
 * of the day as a full card with its actions, the Google events awaiting a
 * patient, then the returns expected that day with a shortcut to book them.
 */
export function DayDetail({
    detail,
    open,
    onClose,
    onBook,
    onEdit,
    onLinkSlot,
}: {
    detail: DayDetailData | null;
    open: boolean;
    onClose: () => void;
    onBook: (target: AppointmentFormTarget) => void;
    onEdit?: (appointmentId: number) => void;
    onLinkSlot: (slot: UnlinkedSlot) => void;
}) {
    return (
        <Dialog open={open && detail !== null} onOpenChange={(next) => !next && onClose()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-md space-y-4 overflow-y-auto rounded-2xl p-4 sm:p-6">
                <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                    {detail?.heading}
                </DialogTitle>

                <div className="space-y-2">
                    {detail?.appointments.map((appointment) => (
                        <AppointmentCard
                            key={appointment.id}
                            appointment={appointment}
                            context="calendar"
                            onEdit={onEdit}
                        />
                    ))}

                    {detail?.unlinkedSlots.map((slot) => (
                        <UnlinkedSlotCard key={slot.id} slot={slot} onLink={onLinkSlot} />
                    ))}

                    {detail?.returns.map((item) => (
                        <div key={`${item.patientId}-${item.category}`} className="flex items-stretch gap-1">
                            <Link
                                href={`/patients/${item.patientId}`}
                                className="flex min-w-0 flex-1 items-center gap-2 rounded-xl px-3 py-2 text-zinc-500 transition-colors hover:bg-zinc-100"
                            >
                                <RotateCcwIcon className={cn('size-4 shrink-0', returnColor(item.category))} />
                                <span className="min-w-0 flex-1">
                                    <span className="block truncate text-sm">{item.patientName}</span>
                                    <span className="block truncate text-xs">
                                        Retorno previsto · {item.categoryLabel}
                                    </span>
                                </span>
                            </Link>
                            <button
                                type="button"
                                onClick={() =>
                                    onBook({
                                        patient: { id: item.patientId, name: item.patientName },
                                        category: item.category,
                                        visitType: 'retorno',
                                    })
                                }
                                aria-label="Agendar retorno"
                                className="inline-flex size-8 shrink-0 items-center justify-center self-center rounded-lg text-[#C18080] transition-colors hover:bg-[#FAF5F5] active:scale-95"
                            >
                                <CalendarIcon className="size-4" />
                            </button>
                        </div>
                    ))}
                </div>
            </DialogContent>
        </Dialog>
    );
}
