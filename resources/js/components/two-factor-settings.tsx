import { router, useForm } from '@inertiajs/react';
import { Check, Copy, Eye, EyeOff, LockKeyhole, QrCode, RefreshCw } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/badge';
import { Field, FieldError, Input, Label, PasswordInput, PrimaryButton } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

export interface TwoFactorState {
    enabled: boolean;
    unlocked: boolean;
    setup: { qrCodeSvg: string; setupKey: string } | null;
    setupFailed: boolean;
    recoveryCodes: string[];
    recoveryCodesFailed: boolean;
}

const visit = { preserveState: true, preserveScroll: true } as const;

const secondaryButton =
    'inline-flex items-center justify-center gap-2 rounded-xl border border-zinc-200 bg-white px-4 py-2.5 text-sm font-medium text-zinc-700 transition-colors hover:bg-zinc-50 disabled:opacity-60';

/** The Livewire security section's two-factor card: setup modal, recovery codes and disabling. */
export function TwoFactorSettings({ state }: { state: TwoFactorState }) {
    return (
        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <div className="flex items-center justify-between">
                <h2 className="font-serif text-base font-semibold text-charcoal">Autenticação em dois fatores</h2>
                {state.enabled ? <Badge color="green">Ativada</Badge> : <Badge color="zinc">Desativada</Badge>}
            </div>

            {!state.unlocked && <PasswordConfirmation />}
            {state.unlocked && state.enabled && <Enabled state={state} />}
            {state.unlocked && !state.enabled && <Disabled state={state} />}
        </div>
    );
}

function PasswordConfirmation() {
    const { data, setData, post, processing, errors, reset } = useForm({ password: '' });

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                post('/settings/password-confirmation', { ...visit, onFinish: () => reset() });
            }}
            className="space-y-4"
        >
            <p className="text-sm text-zinc-500">
                Por segurança, confirme sua senha para ativar, desativar ou ver os códigos de recuperação.
            </p>

            <Field>
                <Label htmlFor="two_factor_password">Senha</Label>
                <PasswordInput
                    id="two_factor_password"
                    value={data.password}
                    onChange={(event) => setData('password', event.target.value)}
                    autoComplete="current-password"
                    invalid={!!errors.password}
                    required
                />
                <FieldError>{errors.password}</FieldError>
            </Field>

            <PrimaryButton type="submit" disabled={processing}>
                Confirmar senha para gerenciar
            </PrimaryButton>
        </form>
    );
}

function Enabled({ state }: { state: TwoFactorState }) {
    const [disabling, setDisabling] = useState(false);

    function disable() {
        router.delete('/settings/two-factor', {
            ...visit,
            onStart: () => setDisabling(true),
            onFinish: () => setDisabling(false),
        });
    }

    return (
        <div className="space-y-4">
            <p className="text-sm text-zinc-500">
                Você será solicitado a informar um PIN seguro e aleatório durante o login, obtido no aplicativo
                compatível com TOTP no seu celular.
            </p>

            <button
                type="button"
                onClick={disable}
                disabled={disabling}
                className="rounded-xl bg-red-500 px-6 py-2.5 text-sm font-medium text-white transition-all hover:bg-red-600 active:scale-95 disabled:opacity-60"
            >
                Desativar autenticação em dois fatores
            </button>

            <RecoveryCodes codes={state.recoveryCodes} failed={state.recoveryCodesFailed} />
        </div>
    );
}

function RecoveryCodes({ codes, failed }: { codes: string[]; failed: boolean }) {
    const [visible, setVisible] = useState(false);
    const [regenerating, setRegenerating] = useState(false);

    function regenerate() {
        router.post(
            '/settings/two-factor/recovery-codes',
            {},
            {
                ...visit,
                onStart: () => setRegenerating(true),
                onFinish: () => setRegenerating(false),
            },
        );
    }

    return (
        <div className="space-y-4 rounded-xl border border-zinc-200 py-5">
            <div className="space-y-1 px-5">
                <div className="flex items-center gap-2">
                    <LockKeyhole aria-hidden="true" className="size-4 text-zinc-500" />
                    <h3 className="text-base font-medium text-zinc-800">Códigos de recuperação</h3>
                </div>
                <p className="text-sm text-zinc-500">
                    Os códigos de recuperação permitem que você recupere o acesso caso perca o dispositivo do seu
                    segundo fator. Guarde-os em um gerenciador de senhas seguro.
                </p>
            </div>

            <div className="space-y-3 px-5">
                <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                    <PrimaryButton
                        onClick={() => setVisible((open) => !open)}
                        aria-expanded={visible}
                        aria-controls="recovery-codes-section"
                        className="inline-flex items-center justify-center gap-2"
                    >
                        {visible ? (
                            <EyeOff aria-hidden="true" className="size-4" />
                        ) : (
                            <Eye aria-hidden="true" className="size-4" />
                        )}
                        {visible ? 'Ocultar códigos de recuperação' : 'Ver códigos de recuperação'}
                    </PrimaryButton>

                    {visible && codes.length > 0 && (
                        <button type="button" onClick={regenerate} disabled={regenerating} className={secondaryButton}>
                            <RefreshCw aria-hidden="true" className={`size-4 ${regenerating ? 'animate-spin' : ''}`} />
                            Gerar novos códigos
                        </button>
                    )}
                </div>

                {visible && (
                    <div id="recovery-codes-section" className="space-y-3">
                        {failed && (
                            <p role="alert" className="text-sm font-medium text-red-500">
                                Falha ao carregar os códigos de recuperação.
                            </p>
                        )}

                        {codes.length > 0 && (
                            <>
                                <ul
                                    aria-label="Códigos de recuperação"
                                    className={`grid gap-1 rounded-lg bg-zinc-100 p-4 font-mono text-sm ${regenerating ? 'animate-pulse opacity-50' : ''}`}
                                >
                                    {codes.map((code) => (
                                        <li key={code} className="select-text">
                                            {code}
                                        </li>
                                    ))}
                                </ul>
                                <p className="text-xs text-zinc-500">
                                    Cada código de recuperação pode ser usado uma vez para acessar sua conta e será
                                    removido após o uso. Se precisar de mais, clique em Gerar novos códigos acima.
                                </p>
                            </>
                        )}
                    </div>
                )}
            </div>
        </div>
    );
}

function Disabled({ state }: { state: TwoFactorState }) {
    const [open, setOpen] = useState(false);
    const [starting, setStarting] = useState(false);

    function enable() {
        router.post(
            '/settings/two-factor',
            {},
            {
                ...visit,
                onStart: () => setStarting(true),
                onSuccess: () => setOpen(true),
                onFinish: () => setStarting(false),
            },
        );
    }

    return (
        <div className="space-y-4">
            <p className="text-sm text-zinc-500">
                Quando você ativar a autenticação em dois fatores, será solicitado um PIN seguro durante o login. Esse
                PIN pode ser obtido em um aplicativo compatível com TOTP no seu celular.
            </p>

            <PrimaryButton onClick={enable} disabled={starting}>
                Ativar autenticação em dois fatores
            </PrimaryButton>

            <SetupDialog open={open} onClose={() => setOpen(false)} state={state} />
        </div>
    );
}

function SetupDialog({ open, onClose, state }: { open: boolean; onClose: () => void; state: TwoFactorState }) {
    const [verifying, setVerifying] = useState(false);
    const { data, setData, post, processing, errors, reset, clearErrors } = useForm({ code: '' });

    function close() {
        setVerifying(false);
        reset();
        clearErrors();
        onClose();
    }

    function back() {
        setVerifying(false);
        reset();
        clearErrors();
    }

    function confirm(event: React.FormEvent) {
        event.preventDefault();

        post('/settings/two-factor/confirmation', { ...visit, onSuccess: close });
    }

    return (
        <Dialog open={open} onOpenChange={(next) => !next && close()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-md overflow-y-auto rounded-2xl p-5 sm:w-full sm:p-6">
                <div className="space-y-6">
                    <div className="flex flex-col items-center space-y-4">
                        <div className="rounded-full border border-stone-100 bg-white p-0.5 shadow-sm">
                            <div className="rounded-full border border-stone-200 bg-stone-100 p-2.5">
                                <QrCode aria-hidden="true" className="size-6 text-zinc-700" />
                            </div>
                        </div>

                        <div className="space-y-2 text-center">
                            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                {verifying ? 'Verificar código de autenticação' : 'Ativar autenticação em dois fatores'}
                            </DialogTitle>
                            <DialogDescription className="text-sm text-zinc-500">
                                {verifying
                                    ? 'Informe o código de 6 dígitos do seu aplicativo autenticador.'
                                    : 'Para concluir a ativação da autenticação em dois fatores, escaneie o QR code ou informe a chave de configuração no seu aplicativo autenticador.'}
                            </DialogDescription>
                        </div>
                    </div>

                    {verifying ? (
                        <form onSubmit={confirm} className="space-y-6">
                            <Field>
                                <Label htmlFor="two_factor_code">Código de autenticação</Label>
                                <Input
                                    id="two_factor_code"
                                    inputMode="numeric"
                                    pattern="[0-9]*"
                                    maxLength={6}
                                    autoComplete="one-time-code"
                                    autoFocus
                                    value={data.code}
                                    onChange={(event) => setData('code', event.target.value.replace(/\D/g, ''))}
                                    invalid={!!errors.code}
                                    className="text-center font-mono tracking-[0.5em]"
                                />
                                <FieldError>{errors.code}</FieldError>
                            </Field>

                            <div className="flex items-center gap-3">
                                <button type="button" onClick={back} className={`${secondaryButton} flex-1`}>
                                    Voltar
                                </button>
                                <PrimaryButton
                                    type="submit"
                                    disabled={processing || data.code.length < 6}
                                    className="flex-1"
                                >
                                    Confirmar
                                </PrimaryButton>
                            </div>
                        </form>
                    ) : (
                        <SetupKey state={state} onContinue={() => setVerifying(true)} />
                    )}
                </div>
            </DialogContent>
        </Dialog>
    );
}

function SetupKey({ state, onContinue }: { state: TwoFactorState; onContinue: () => void }) {
    const { setup } = state;
    const [copied, setCopied] = useState(false);

    async function copy(key: string) {
        try {
            await navigator.clipboard.writeText(key);
            setCopied(true);
            setTimeout(() => setCopied(false), 1500);
        } catch {
            console.warn('Could not copy to clipboard');
        }
    }

    return (
        <>
            {state.setupFailed && (
                <p role="alert" className="text-center text-sm font-medium text-red-500">
                    Falha ao carregar os dados de configuração.
                </p>
            )}

            <div className="flex justify-center">
                <div className="flex aspect-square w-64 items-center justify-center overflow-hidden rounded-lg border border-stone-200 p-4">
                    {setup ? (
                        <div
                            className="rounded bg-white p-3 [&>svg]:h-auto [&>svg]:w-full"
                            dangerouslySetInnerHTML={{ __html: setup.qrCodeSvg }}
                        />
                    ) : (
                        <div className="size-full animate-pulse rounded bg-stone-100" />
                    )}
                </div>
            </div>

            <PrimaryButton onClick={onContinue} disabled={!setup} className="w-full">
                Continuar
            </PrimaryButton>

            <div className="space-y-4">
                <div className="relative flex w-full items-center justify-center">
                    <div className="absolute inset-0 top-1/2 h-px w-full bg-stone-200" />
                    <span className="relative bg-white px-2 text-sm text-stone-600">
                        ou informe o código manualmente
                    </span>
                </div>

                {setup && (
                    <div className="flex items-stretch rounded-xl border border-stone-200">
                        <input
                            type="text"
                            readOnly
                            value={setup.setupKey}
                            aria-label="Chave de configuração"
                            className="w-full bg-transparent p-3 font-mono text-stone-900 outline-none"
                        />
                        <button
                            type="button"
                            onClick={() => void copy(setup.setupKey)}
                            aria-label="Copiar chave"
                            className="border-l border-stone-200 px-3 transition-colors"
                        >
                            {copied ? (
                                <Check aria-hidden="true" className="size-4 text-green-500" />
                            ) : (
                                <Copy aria-hidden="true" className="size-4" />
                            )}
                        </button>
                    </div>
                )}
            </div>
        </>
    );
}
