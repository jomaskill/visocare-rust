import { Link, router } from '@inertiajs/react';
import { CircleCheck, CircleX, RefreshCw, SquarePen, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';

import { Badge } from '@/components/badge';
import { WhatsAppIcon } from '@/components/icons';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';

export type AppointmentState = 'unconfirmed' | 'confirmed' | 'compareceu' | 'faltou' | 'cancelado';

export type AppointmentPill = 'cancelar' | 'confirmar' | 'faltou' | 'compareceu';

export type AppointmentUndo = 'confirmation' | 'outcome';

export interface AppointmentCardData {
    id: number;
    patientName: string;
    /** `HH:MM` in Brasília, or `null` for a visit booked without a time. */
    time: string | null;
    durationMinutes: number;
    title: string;
    state: AppointmentState;
    statusLabel: string | null;
    undo: AppointmentUndo | null;
    pills: AppointmentPill[];
    isMuted: boolean;
    isCancelled: boolean;
    needsReview: boolean;
    timeChangedInGoogle: boolean;
    /** A `wa.me` link asking the patient to confirm, or `null` without a usable phone. */
    whatsappUrl: string | null;
    whatsappOpenedAt: string | null;
    rescheduledFrom: string | null;
    procedureUrl: string | null;
    registerProcedureUrl: string | null;
}

export type AppointmentCardContext = 'today' | 'today-modal' | 'tomorrow' | 'calendar' | 'patient';

const shells: Record<AppointmentCardContext, string> = {
    today: '@container space-y-3 border-b border-zinc-100 bg-white p-4',
    tomorrow: '@container space-y-3 border-b border-zinc-100 bg-white p-4',
    'today-modal': '@container space-y-3 bg-white p-4',
    calendar: '@container space-y-3 rounded-2xl border border-zinc-100 bg-white p-4 shadow-sm',
    patient: '@container space-y-3 rounded-2xl border border-zinc-100 bg-white p-4 shadow-sm',
};

const stateBars: Record<AppointmentState, string> = {
    unconfirmed: 'bg-[#C18080]',
    confirmed: 'bg-emerald-400',
    compareceu: 'bg-emerald-600',
    faltou: 'bg-red-500',
    cancelado: 'bg-zinc-300',
};

const pillLabels: Record<AppointmentPill, string> = {
    cancelar: 'Cancelar',
    confirmar: 'Confirmar',
    faltou: 'Faltou',
    compareceu: 'Compareceu',
};

const pillOutcomes: Partial<Record<AppointmentPill, string>> = {
    cancelar: 'cancelado',
    faltou: 'faltou',
    compareceu: 'compareceu',
};

const statusTones: Partial<Record<AppointmentState, string>> = {
    faltou: 'text-red-600',
    cancelado: 'text-zinc-600',
};

/**
 * The `x-scheduling.appointment-card` Blade component. The edit button shows
 * where the page hosts the appointment dialog and passes `onEdit`.
 */
export function AppointmentCard({
    appointment,
    context,
    onEdit,
}: {
    appointment: AppointmentCardData;
    context: AppointmentCardContext;
    onEdit?: (appointmentId: number) => void;
}) {
    const missed = appointment.state === 'faltou' || appointment.state === 'cancelado';
    const [pending, setPending] = useState<AppointmentPill | AppointmentUndo | null>(null);
    const url = `/appointments/${appointment.id}`;

    const visit = {
        preserveScroll: true,
        onError: (errors: Record<string, string>) => {
            if (errors.appointment) {
                toast.error(errors.appointment);
            }
        },
        onFinish: () => setPending(null),
    };

    function act(pill: AppointmentPill) {
        if (pill === 'cancelar' && !window.confirm('Cancelar este atendimento?')) {
            return;
        }

        setPending(pill);

        const outcome = pillOutcomes[pill];

        if (outcome === undefined) {
            router.post(`${url}/confirmation`, {}, visit);
        } else {
            router.post(`${url}/outcome`, { outcome }, visit);
        }
    }

    function undo(step: AppointmentUndo) {
        setPending(step);
        router.delete(`${url}/${step}`, visit);
    }

    const whatsappUrl = context === 'tomorrow' ? appointment.whatsappUrl : null;
    const editable = onEdit !== undefined && !appointment.isMuted;

    function recordWhatsAppOpened() {
        router.post(`${url}/whatsapp-opening`, {}, { preserveScroll: true });
    }

    return (
        <div
            className={cn(shells[context], appointment.isMuted && 'opacity-60')}
            data-appointment-card
            data-appointment-context={context}
            data-appointment-state={appointment.state}
        >
            <div className="relative space-y-0.5 pl-3">
                <span
                    aria-hidden="true"
                    className={cn('absolute inset-y-0.5 left-0 w-1 rounded-full', stateBars[appointment.state])}
                />

                <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                        <p
                            className={cn(
                                'truncate text-sm font-semibold text-charcoal',
                                appointment.isCancelled && 'line-through',
                            )}
                        >
                            {appointment.patientName}
                        </p>

                        <div className="text-xs text-zinc-600">
                            {appointment.time === null ? (
                                <Badge color="zinc">Sem horário</Badge>
                            ) : (
                                `${appointment.time} · ${appointment.durationMinutes} min`
                            )}
                        </div>

                        <p className="text-sm font-medium whitespace-normal text-charcoal">{appointment.title}</p>
                    </div>

                    {(appointment.needsReview || whatsappUrl !== null || editable) && (
                        <div className="flex shrink-0 items-center gap-3">
                            {appointment.needsReview && (
                                <TooltipProvider>
                                    <Tooltip>
                                        <TooltipTrigger asChild>
                                            <span tabIndex={0} aria-label="Horário alterado nos dois lados">
                                                <TriangleAlert className="size-4 shrink-0 text-amber-500" />
                                            </span>
                                        </TooltipTrigger>
                                        <TooltipContent>
                                            Horário alterado nos dois lados — confira antes de confirmar.
                                        </TooltipContent>
                                    </Tooltip>
                                </TooltipProvider>
                            )}

                            {whatsappUrl !== null && (
                                <a
                                    href={whatsappUrl}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    aria-label="Abrir WhatsApp"
                                    onClick={recordWhatsAppOpened}
                                    className="relative inline-flex size-8 shrink-0 items-center justify-center rounded-full text-emerald-600 transition-colors before:absolute before:-inset-1.5 hover:bg-emerald-50 active:scale-95"
                                >
                                    <WhatsAppIcon className="size-4.5" />
                                </a>
                            )}

                            {editable && (
                                <button
                                    type="button"
                                    onClick={() => onEdit(appointment.id)}
                                    aria-label="Editar agendamento"
                                    className="relative inline-flex size-8 shrink-0 items-center justify-center rounded-full text-zinc-400 transition-colors before:absolute before:-inset-1.5 hover:bg-zinc-50 active:scale-95"
                                >
                                    <SquarePen className="size-4.5" />
                                </button>
                            )}
                        </div>
                    )}
                </div>

                {context === 'tomorrow' && appointment.whatsappOpenedAt !== null && (
                    <p className="text-xs text-zinc-600">Mensagem aberta às {appointment.whatsappOpenedAt}</p>
                )}

                {appointment.rescheduledFrom !== null && (
                    <p className="text-xs text-zinc-600">Remarcado de {appointment.rescheduledFrom}</p>
                )}

                {appointment.timeChangedInGoogle && (
                    <p className="flex items-center gap-1 text-xs text-amber-600">
                        <RefreshCw className="size-3" />
                        Horário alterado no Google Agenda
                    </p>
                )}
            </div>

            {(appointment.statusLabel !== null ||
                appointment.pills.length > 0 ||
                appointment.procedureUrl !== null ||
                appointment.registerProcedureUrl !== null) && (
                <div data-card-footer className="flex flex-col gap-3 @lg:flex-row @lg:items-end @lg:justify-between">
                    <div data-response-area className="flex flex-col gap-2">
                        {appointment.statusLabel !== null && (
                            <p
                                data-appointment-status
                                className={cn(
                                    'flex flex-wrap items-center gap-x-1 text-xs font-medium',
                                    statusTones[appointment.state] ?? 'text-emerald-700',
                                )}
                            >
                                {missed ? <CircleX className="size-4" /> : <CircleCheck className="size-4" />}
                                {appointment.statusLabel}

                                {appointment.undo !== null && (
                                    <>
                                        <span aria-hidden="true">·</span>
                                        <button
                                            type="button"
                                            data-undo={appointment.undo}
                                            onClick={() => appointment.undo !== null && undo(appointment.undo)}
                                            disabled={pending === appointment.undo}
                                            aria-label={`Desfazer ${appointment.undo === 'confirmation' ? 'confirmação' : 'desfecho'} de ${appointment.patientName}`}
                                            className="inline-flex min-h-11 items-center px-2 text-xs font-medium text-zinc-600 underline underline-offset-2"
                                        >
                                            Desfazer
                                        </button>
                                    </>
                                )}
                            </p>
                        )}

                        {appointment.pills.length > 0 && (
                            <div
                                role="group"
                                aria-label={`Ações do agendamento de ${appointment.patientName}`}
                                className="flex flex-wrap gap-x-2 gap-y-3"
                            >
                                {appointment.pills.map((pill) => (
                                    <button
                                        key={pill}
                                        type="button"
                                        data-action-pill={pill}
                                        onClick={() => act(pill)}
                                        disabled={pending === pill}
                                        className={cn(
                                            'relative inline-flex h-8 flex-auto items-center justify-center rounded-full px-3.5 text-sm font-medium whitespace-nowrap transition-colors before:absolute before:inset-x-0 before:-inset-y-1.5 active:scale-95 disabled:opacity-50 @lg:flex-none',
                                            pill === 'confirmar' || pill === 'compareceu'
                                                ? 'bg-emerald-700 text-white hover:bg-emerald-800'
                                                : 'bg-zinc-100 text-zinc-900 hover:bg-zinc-200',
                                        )}
                                    >
                                        {pillLabels[pill]}
                                    </button>
                                ))}
                            </div>
                        )}
                    </div>

                    {appointment.registerProcedureUrl !== null && (
                        <Link
                            href={appointment.registerProcedureUrl}
                            data-procedure-action="registrar"
                            className="relative inline-flex h-8 w-full items-center justify-center rounded-full bg-[#F4E1E1] px-4 text-sm font-medium whitespace-nowrap text-[#8A4B4B] transition-colors before:absolute before:inset-x-0 before:-inset-y-1.5 hover:bg-[#EFD6D6] active:scale-95 @lg:w-auto"
                        >
                            Registrar procedimento
                        </Link>
                    )}

                    {appointment.procedureUrl !== null && (
                        <Link
                            href={appointment.procedureUrl}
                            data-procedure-action="ver"
                            className="relative inline-flex h-8 w-full items-center justify-center rounded-full bg-zinc-100 px-4 text-sm font-medium whitespace-nowrap text-zinc-900 transition-colors before:absolute before:inset-x-0 before:-inset-y-1.5 hover:bg-zinc-200 active:scale-95 @lg:w-auto"
                        >
                            Ver procedimento
                        </Link>
                    )}
                </div>
            )}
        </div>
    );
}
