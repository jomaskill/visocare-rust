import { router, usePage } from '@inertiajs/react';
import { CircleCheck, TriangleAlert } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { FieldError } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

import { ConnectLink, SuccessCallout, dangerButton } from './google-account';

export interface GoogleCalendarState {
    available: boolean;
    passwordConfirmed: boolean;
    connection: {
        email: string | null;
        status: 'active' | 'paused' | 'calendar_deleted';
        synced: boolean;
    } | null;
}

const ghostButton =
    'rounded-xl px-4 py-2.5 text-sm font-medium text-zinc-600 transition-colors hover:bg-zinc-100 disabled:opacity-60';

const connectHref = '/settings/google-calendar/connect';

/** The Livewire `google-calendar` section: the dedicated "VisoCare" calendar. */
export function GoogleCalendarSection({ state }: { state: GoogleCalendarState }) {
    const page = usePage<{ errors: Record<string, string> }>();
    const errors = page.props.errors;
    const connected = page.flash.googleCalendar === 'connected';
    const connection = state.connection;
    const [showDisconnect, setShowDisconnect] = useState(false);
    const [disconnecting, setDisconnecting] = useState(false);
    const [recreating, setRecreating] = useState(false);

    function disconnect() {
        router.delete('/settings/google-calendar', {
            preserveScroll: true,
            onStart: () => setDisconnecting(true),
            onFinish: () => setDisconnecting(false),
            onSuccess: () => setShowDisconnect(false),
        });
    }

    function recreate() {
        router.post(
            '/settings/google-calendar/recreation',
            {},
            {
                preserveScroll: true,
                onStart: () => setRecreating(true),
                onFinish: () => setRecreating(false),
            },
        );
    }

    return (
        <div id="google-agenda">
            {errors.google_calendar && (
                <div className="mt-6">
                    <FieldError>{errors.google_calendar}</FieldError>
                </div>
            )}

            {(state.available || connection) && (
                <div className="mt-6 space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <div>
                        <h2 className="font-serif text-base font-semibold text-charcoal">Google Agenda</h2>
                    </div>

                    <div className="flex w-full flex-col space-y-4 text-sm">
                        {connected && <SuccessCallout>Google Agenda conectada.</SuccessCallout>}

                        {connection ? (
                            <div className="space-y-2">
                                <p className="text-zinc-700">
                                    Conectado a{' '}
                                    <span className="truncate" title={connection.email ?? undefined}>
                                        {connection.email}
                                    </span>{' '}
                                    &middot; calendário &quot;VisoCare&quot;
                                </p>

                                {connection.status === 'calendar_deleted' && (
                                    <WarningCallout heading='O calendário "VisoCare" foi apagado no Google.'>
                                        Recrie o calendário para retomar a sincronização.
                                    </WarningCallout>
                                )}

                                {connection.status === 'paused' && (
                                    <WarningCallout heading="A sincronização com o Google Agenda está pausada.">
                                        Nada foi apagado. Reconecte para retomar a sincronização.
                                    </WarningCallout>
                                )}

                                {connection.status === 'active' && connection.synced && (
                                    <div className="flex items-center gap-1 text-emerald-600">
                                        <CircleCheck aria-hidden="true" className="size-4" />
                                        <span>Sincronizado</span>
                                    </div>
                                )}

                                <div className="flex justify-start gap-2">
                                    {connection.status === 'calendar_deleted' && state.available && (
                                        <button
                                            type="button"
                                            onClick={recreate}
                                            disabled={recreating}
                                            className="rounded-xl bg-deep-rose px-6 py-2.5 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                                        >
                                            Recriar calendário no Google
                                        </button>
                                    )}

                                    {connection.status === 'paused' && state.available && (
                                        <ConnectLink href={connectHref} passwordConfirmed={state.passwordConfirmed}>
                                            Reconectar Google Agenda
                                        </ConnectLink>
                                    )}

                                    <button
                                        type="button"
                                        onClick={() => setShowDisconnect(true)}
                                        className={dangerButton}
                                    >
                                        Desconectar Google Agenda
                                    </button>
                                </div>
                            </div>
                        ) : (
                            <>
                                <p className="text-zinc-500">
                                    Sincronize seus agendamentos com um calendário dedicado &quot;VisoCare&quot; na sua
                                    conta Google.
                                </p>

                                <div className="flex justify-start">
                                    <ConnectLink href={connectHref} passwordConfirmed={state.passwordConfirmed}>
                                        Conectar Google Agenda
                                    </ConnectLink>
                                </div>
                            </>
                        )}

                        <p className="text-xs text-zinc-500">
                            Ao conectar, o VisoCare cria um calendário chamado &quot;VisoCare&quot; na sua conta Google
                            e envia para ele: nome do paciente, procedimento (ou tipo de visita), data, horário e
                            duração de cada agendamento. CPF, telefone, endereço, anotações clínicas, fotos, marcações,
                            valores e dados de assinatura nunca são enviados ao Google.
                        </p>
                    </div>
                </div>
            )}

            {connection && (
                <Dialog open={showDisconnect} onOpenChange={setShowDisconnect}>
                    <DialogContent className="max-w-md space-y-4">
                        <div>
                            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                Desconectar Google Agenda?
                            </DialogTitle>
                            <DialogDescription className="mt-2 text-sm text-zinc-500">
                                O calendário &quot;VisoCare&quot; será apagado da sua conta Google, junto com todos os
                                eventos exportados. Seus agendamentos continuam salvos no VisoCare.
                            </DialogDescription>
                        </div>

                        <FieldError>{errors.google_calendar_disconnect}</FieldError>

                        <div className="flex justify-end gap-2">
                            <button type="button" onClick={() => setShowDisconnect(false)} className={ghostButton}>
                                Cancelar
                            </button>

                            <button
                                type="button"
                                onClick={disconnect}
                                disabled={disconnecting}
                                className={dangerButton}
                            >
                                Desconectar
                            </button>
                        </div>
                    </DialogContent>
                </Dialog>
            )}
        </div>
    );
}

function WarningCallout({ heading, children }: { heading: string; children: ReactNode }) {
    return (
        <div className="flex gap-2 rounded-xl border border-amber-200 bg-amber-50 p-4 text-amber-900">
            <TriangleAlert aria-hidden="true" className="mt-0.5 size-5 shrink-0" />
            <div>
                <p className="font-medium">{heading}</p>
                <p className="mt-1">{children}</p>
            </div>
        </div>
    );
}
