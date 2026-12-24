import { router } from '@inertiajs/react';

import { WaitingList } from './waiting-list';

export interface EvaluationRequest {
    id: number;
    name: string;
    services: string;
    preference: string;
    note: string | null;
    askedOn: string | null;
    whatsappUrl: string;
}

/** "Pedidos de avaliação": people who wrote from the "Quanto custa" page and are not patients yet. */
export function EvaluationRequestList({ requests }: { requests: EvaluationRequest[] }) {
    return (
        <WaitingList
            title="Pedidos de avaliação"
            entries={requests.map((request) => ({
                id: request.id,
                name: request.name,
                href: null,
                details: [request.services, request.preference],
                askedOn: request.askedOn,
                note: request.note,
                whatsappUrl: request.whatsappUrl,
                actionLabel: 'Cadastrar paciente',
                onAction: () => router.post(`/evaluation-requests/${request.id}/patient`),
                onDismiss: () => {
                    if (window.confirm(`Dispensar o pedido de ${request.name}?`)) {
                        router.delete(`/evaluation-requests/${request.id}`, { preserveScroll: true });
                    }
                },
            }))}
        />
    );
}
