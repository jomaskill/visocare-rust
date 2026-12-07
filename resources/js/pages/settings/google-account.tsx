import { router, useForm, usePage } from '@inertiajs/react';
import { CircleCheck } from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { Field, FieldError, Label, PasswordInput, PrimaryButton } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

export interface GoogleAccountState {
    available: boolean;
    passwordConfirmed: boolean;
    identity: { email: string | null; linkedOn: string } | null;
}

export const dangerButton =
    'rounded-xl bg-red-500 px-6 py-2.5 text-sm font-medium text-white transition-all hover:bg-red-600 active:scale-95 disabled:opacity-60';

/** The Livewire `google-connection` section: linking a Google account to sign in with. */
export function GoogleAccountSection({ state }: { state: GoogleAccountState }) {
    const page = usePage<{ errors: Record<string, string> }>();
    const errors = page.props.errors;
    const connected = page.flash.googleConnection === 'connected';
    const [disconnecting, setDisconnecting] = useState(false);

    function disconnect() {
        router.delete('/settings/security/google', {
            preserveScroll: true,
            onStart: () => setDisconnecting(true),
            onFinish: () => setDisconnecting(false),
        });
    }

    return (
        <div id="conta-google">
            {errors.google && (
                <div className="mt-6">
                    <FieldError>{errors.google}</FieldError>
                </div>
            )}

            {(state.available || state.identity) && (
                <div className="mt-6 space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <div>
                        <h2 className="font-serif text-base font-semibold text-charcoal">Conta Google</h2>
                        <p className="mt-0.5 text-xs text-zinc-400">
                            Entre com o Google sem digitar a senha. Sua senha continua valendo.
                        </p>
                    </div>

                    <div className="flex w-full flex-col space-y-6 text-sm">
                        {connected && <SuccessCallout>Conta Google conectada.</SuccessCallout>}

                        {state.identity ? (
                            <div className="space-y-4">
                                <p className="text-zinc-700">
                                    Conectada a {state.identity.email ?? 'sua conta Google'} desde{' '}
                                    {state.identity.linkedOn}
                                </p>

                                <p className="text-zinc-500">
                                    Se perder o acesso a essa conta Google, entre com seu e-mail e senha.
                                </p>

                                <div className="flex justify-start">
                                    <button
                                        type="button"
                                        onClick={disconnect}
                                        disabled={disconnecting}
                                        className={dangerButton}
                                    >
                                        Desconectar
                                    </button>
                                </div>
                            </div>
                        ) : (
                            <div className="flex justify-start">
                                <ConnectLink
                                    href="/settings/security/google/connect"
                                    passwordConfirmed={state.passwordConfirmed}
                                >
                                    Conectar conta Google
                                </ConnectLink>
                            </div>
                        )}
                    </div>
                </div>
            )}
        </div>
    );
}

export function SuccessCallout({ children }: { children: ReactNode }) {
    return (
        <div
            role="status"
            className="flex items-center gap-2 rounded-xl border border-emerald-200 bg-emerald-50 p-4 font-medium text-emerald-800"
        >
            <CircleCheck aria-hidden="true" className="size-5 shrink-0" />
            {children}
        </div>
    );
}

/**
 * A link to one of the Google consent screens. They sit behind a fresh password
 * confirmation, so a stale one is asked for first and the browser then leaves
 * for Google with a full page load.
 */
export function ConnectLink({
    href,
    passwordConfirmed,
    className,
    children,
}: {
    href: string;
    passwordConfirmed: boolean;
    /** Replaces the primary look, for a link styled like its surroundings. */
    className?: string;
    children: ReactNode;
}) {
    const [open, setOpen] = useState(false);
    const { data, setData, post, processing, errors, reset } = useForm({
        password: '',
    });
    const linkClass =
        className ??
        'inline-block rounded-xl bg-deep-rose px-6 py-2.5 text-sm font-medium text-white transition-all active:scale-95';

    if (passwordConfirmed) {
        return (
            <a href={href} className={linkClass}>
                {children}
            </a>
        );
    }

    function confirm(event: React.FormEvent) {
        event.preventDefault();

        post('/settings/password-confirmation', {
            preserveState: true,
            preserveScroll: true,
            onSuccess: () => window.location.assign(href),
            onFinish: () => reset(),
        });
    }

    return (
        <>
            {className ? (
                <button type="button" onClick={() => setOpen(true)} className={className}>
                    {children}
                </button>
            ) : (
                <PrimaryButton onClick={() => setOpen(true)}>{children}</PrimaryButton>
            )}

            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent className="max-w-md">
                    <form onSubmit={confirm} className="space-y-6">
                        <div className="space-y-2">
                            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                Confirmar senha
                            </DialogTitle>
                            <DialogDescription className="text-sm text-zinc-500">
                                Esta é uma área segura do aplicativo. Confirme sua senha antes de continuar.
                            </DialogDescription>
                        </div>

                        <Field>
                            <Label htmlFor={`${href}-password`}>Senha</Label>
                            <PasswordInput
                                id={`${href}-password`}
                                value={data.password}
                                onChange={(event) => setData('password', event.target.value)}
                                autoComplete="current-password"
                                invalid={!!errors.password}
                                required
                            />
                            <FieldError>{errors.password}</FieldError>
                        </Field>

                        <PrimaryButton type="submit" disabled={processing} className="w-full">
                            Confirmar
                        </PrimaryButton>
                    </form>
                </DialogContent>
            </Dialog>
        </>
    );
}
