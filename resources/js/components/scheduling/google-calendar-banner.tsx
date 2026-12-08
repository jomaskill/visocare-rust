import { router } from '@inertiajs/react';
import { TriangleAlert } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { ConnectLink } from '@/pages/settings/google-account';

/** Which Google Agenda warning the page shows, if any. */
export interface GoogleCalendarBannerState {
    banner: 'paused' | 'calendar_deleted' | 'connect' | null;
    /** Google is configured, so the warning can offer its fix. */
    canConnect: boolean;
    passwordConfirmed: boolean;
}

const connectHref = '/settings/google-calendar/connect';

const actionButton =
    'inline-flex h-8 items-center rounded-md border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-sm font-medium text-zinc-800 shadow-xs hover:bg-zinc-50 disabled:opacity-75';

/**
 * The `scheduling.google-calendar-banner` component on Início, and the
 * agenda's "Conecte o Google Agenda" prompt.
 */
export function GoogleCalendarBanner({ state }: { state: GoogleCalendarBannerState }) {
    const [recreating, setRecreating] = useState(false);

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

    switch (state.banner) {
        case 'calendar_deleted':
            return (
                <WarningCallout
                    heading='O calendário "VisoCare" foi apagado no Google.'
                    text="Recrie o calendário para retomar a sincronização."
                    action={
                        state.canConnect && (
                            <button type="button" onClick={recreate} disabled={recreating} className={actionButton}>
                                Recriar calendário no Google
                            </button>
                        )
                    }
                />
            );
        case 'paused':
            return (
                <WarningCallout
                    heading="A sincronização com o Google Agenda está pausada."
                    text="Nada foi apagado. Reconecte para retomar a sincronização."
                    action={
                        state.canConnect && (
                            <ConnectLink
                                href={connectHref}
                                passwordConfirmed={state.passwordConfirmed}
                                className={actionButton}
                            >
                                Reconectar Google Agenda
                            </ConnectLink>
                        )
                    }
                />
            );
        case 'connect':
            return (
                <WarningCallout
                    heading="Conecte o Google Agenda"
                    text="Conecte sua conta Google para sincronizar os agendamentos do VisoCare com um calendário dedicado no Google Agenda."
                    action={
                        <ConnectLink
                            href={connectHref}
                            passwordConfirmed={state.passwordConfirmed}
                            className={actionButton}
                        >
                            Conectar Google Agenda
                        </ConnectLink>
                    }
                />
            );
        default:
            return null;
    }
}

/** A Flux `callout` with the warning variant and the exclamation icon. */
function WarningCallout({ heading, text, action }: { heading: string; text: string; action?: ReactNode }) {
    return (
        <div className="@container flex rounded-xl border border-yellow-400 bg-yellow-50 p-2">
            <div className="flex items-baseline ps-2 pe-0 py-2">
                <TriangleAlert aria-hidden="true" className="inline-block size-5 text-yellow-500" />
            </div>

            <div className="flex-1 ps-2">
                <div className="flex flex-1 flex-col justify-center gap-2 py-2 pe-3 @md:pe-4">
                    <div className="flex items-center gap-2 text-sm font-medium text-yellow-600">{heading}</div>
                    <div className="text-sm text-yellow-700">{text}</div>
                </div>

                {action && <div className="flex items-center gap-2 self-start py-2">{action}</div>}
            </div>
        </div>
    );
}
