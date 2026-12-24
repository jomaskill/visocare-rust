import { router } from '@inertiajs/react';

import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';

import { WaitingList } from './waiting-list';

export interface AcceptedQuote {
    id: number;
    planId: number;
    patientId: number;
    patientName: string;
    title: string;
    /** `Fases 1 e 2 · R$ 2.080,00`. */
    summary: string;
    preference: string | null;
    note: string | null;
    acceptedOn: string | null;
    whatsappUrl: string | null;
}

/** "Orçamentos aceitos": quotes the patient said yes to and nobody booked yet. */
export function AcceptedQuoteList({
    quotes,
    onBook,
}: {
    quotes: AcceptedQuote[];
    onBook: (target: AppointmentFormTarget) => void;
}) {
    return (
        <WaitingList
            title="Orçamentos aceitos"
            entries={quotes.map((quote) => ({
                id: quote.id,
                name: quote.patientName,
                href: `/patients/${quote.patientId}`,
                details: [quote.title, quote.summary, ...(quote.preference ? [quote.preference] : [])],
                askedOn: quote.acceptedOn,
                note: quote.note,
                whatsappUrl: quote.whatsappUrl,
                actionLabel: 'Agendar',
                onAction: () =>
                    onBook({
                        patient: { id: quote.patientId, name: quote.patientName },
                        visitType: 'procedimento',
                        treatmentPlanId: quote.planId,
                    }),
                onDismiss: () => {
                    if (window.confirm(`Dispensar o aceite de ${quote.patientName}?`)) {
                        router.delete(`/accepted-quotes/${quote.id}`, { preserveScroll: true });
                    }
                },
            }))}
        />
    );
}
