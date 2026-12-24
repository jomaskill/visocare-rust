import { Link, router } from '@inertiajs/react';

import { WhatsAppIcon } from '@/components/icons';
import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';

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
    function dismiss(request: ReturnRequest) {
        if (window.confirm(`Dispensar o pedido de ${request.patientName}?`)) {
            router.delete(`/return-requests/${request.id}`, { preserveScroll: true });
        }
    }

    return (
        <div data-return-requests className="border-b border-zinc-100 p-4">
            <h3 className="text-sm font-semibold text-charcoal">Pedidos de retorno ({requests.length})</h3>

            <ul className="divide-y divide-zinc-100">
                {requests.map((request) => (
                    <li key={request.id} className="space-y-3 py-4 last:pb-0">
                        <div className="min-w-0">
                            <Link
                                href={`/patients/${request.patientId}`}
                                className="text-sm font-semibold text-charcoal hover:underline"
                            >
                                {request.patientName}
                            </Link>
                            <p className="text-xs text-zinc-500">
                                {request.categoryLabel} · {request.preference}
                            </p>
                            {request.requestedOn && (
                                <p className="text-xs text-zinc-400">Pediu em {request.requestedOn}</p>
                            )}
                            {request.note && (
                                <p className="mt-2 text-sm break-words whitespace-pre-line text-zinc-600">
                                    {request.note}
                                </p>
                            )}
                        </div>

                        <div className="flex flex-wrap gap-2">
                            <button
                                type="button"
                                onClick={() =>
                                    onBook({
                                        patient: { id: request.patientId, name: request.patientName },
                                        category: request.category,
                                        visitType: 'retorno',
                                        scheduledOn: request.scheduleOn,
                                    })
                                }
                                className="min-h-11 rounded-xl bg-[#C18080] px-5 text-sm font-medium text-white transition-all active:scale-95"
                            >
                                Agendar
                            </button>
                            {request.whatsappUrl && (
                                <a
                                    href={request.whatsappUrl}
                                    target="_blank"
                                    rel="noopener"
                                    className="inline-flex min-h-11 items-center gap-2 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                                >
                                    <WhatsAppIcon className="size-4 text-emerald-600" />
                                    WhatsApp
                                </a>
                            )}
                            <button
                                type="button"
                                onClick={() => dismiss(request)}
                                className="min-h-11 rounded-xl px-4 text-sm font-medium text-zinc-500 transition-colors hover:bg-zinc-100"
                            >
                                Dispensar
                            </button>
                        </div>
                    </li>
                ))}
            </ul>
        </div>
    );
}
