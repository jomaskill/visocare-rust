import { router } from '@inertiajs/react';

import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';

import { WaitingList } from './waiting-list';

export interface ReturnRequest {
    id: number;
    patientId: number;
    patientName: string;
    category: string;
    categoryLabel: string;
    /** `Seg, Qua · Manhã`. */
    preference: string;
    note: string | null;
    requestedOn: string | null;
    /** The day the booking dialog opens on. */
    scheduleOn: string;
    whatsappUrl: string | null;
}

/** "Pedidos de retorno": patients who asked, from their own page, to come back. */
export function ReturnRequestList({
    requests,
    onBook,
}: {
    requests: ReturnRequest[];
    onBook: (target: AppointmentFormTarget) => void;
}) {
    return (
        <WaitingList
            title="Pedidos de retorno"
            entries={requests.map((request) => ({
                id: request.id,
                name: request.patientName,
                href: `/patients/${request.patientId}`,
                details: [`${request.categoryLabel} · ${request.preference}`],
                askedOn: request.requestedOn,
                note: request.note,
                whatsappUrl: request.whatsappUrl,
                actionLabel: 'Agendar',
                onAction: () =>
                    onBook({
                        patient: { id: request.patientId, name: request.patientName },
                        category: request.category,
                        visitType: 'retorno',
                        scheduledOn: request.scheduleOn,
                    }),
                onDismiss: () => {
                    if (window.confirm(`Dispensar o pedido de ${request.patientName}?`)) {
                        router.delete(`/return-requests/${request.id}`, { preserveScroll: true });
                    }
                },
            }))}
        />
    );
}
