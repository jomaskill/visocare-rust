import { router, useHttp } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { Badge } from '@/components/badge';
import { Field, FieldError, Input, Label, PasswordInput, PrimaryButton, Select } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

import { dangerButton } from './google-account';

interface Token {
    id: number;
    name: string;
    hint: string;
    canWrite: boolean;
    expired: boolean;
    expiresOn: string;
    lastUsedOn: string | null;
}

export interface ClaudeState {
    available: boolean;
    endpoint: string;
    validForDays: number;
    tokens: Token[];
}

const ghostButton =
    'rounded-xl px-4 py-2.5 text-sm font-medium text-zinc-600 transition-colors hover:bg-zinc-100 disabled:opacity-60';

/** The tokens a professional connects Claude to their account with. */
export function ClaudeSection({ state }: { state: ClaudeState }) {
    const [creating, setCreating] = useState(false);
    const [revoking, setRevoking] = useState<Token | null>(null);

    if (!state.available && state.tokens.length === 0) {
        return null;
    }

    return (
        <div id="claude" className="mt-6 space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <div>
                <h2 className="font-serif text-base font-semibold text-charcoal">Claude</h2>
                <p className="mt-0.5 text-xs text-zinc-400">
                    Conecte o Claude Code à sua conta com um token de acesso.
                </p>
            </div>

            {state.tokens.length > 0 && (
                <ul className="divide-y divide-zinc-100">
                    {state.tokens.map((token) => (
                        <li key={token.id} className="flex flex-wrap items-center justify-between gap-3 py-3">
                            <div className="min-w-0 text-sm">
                                <p className="flex flex-wrap items-center gap-2 font-medium break-words text-zinc-700">
                                    {token.name}
                                    <Badge color={token.canWrite ? 'amber' : 'zinc'}>
                                        {token.canWrite ? 'Leitura e escrita' : 'Somente leitura'}
                                    </Badge>
                                    {token.expired && <Badge color="rose">Expirado</Badge>}
                                </p>
                                <p className="mt-1 text-xs text-zinc-500">
                                    Final {token.hint} &middot; {token.expired ? 'Expirou' : 'Expira'} em{' '}
                                    {token.expiresOn} &middot;{' '}
                                    {token.lastUsedOn ? `Último uso em ${token.lastUsedOn}` : 'Nunca usado'}
                                </p>
                            </div>
                            <button
                                type="button"
                                onClick={() => setRevoking(token)}
                                aria-label={`Revogar o token ${token.name}`}
                                className={ghostButton}
                            >
                                Revogar
                            </button>
                        </li>
                    ))}
                </ul>
            )}

            {state.available && (
                <>
                    <PrimaryButton onClick={() => setCreating(true)}>Criar token</PrimaryButton>

                    <p className="text-xs text-zinc-500">
                        O que o Claude consulta no VisoCare é enviado à Anthropic, empresa responsável pelo Claude. Quem
                        tiver o token age em seu nome: não o compartilhe e revogue-o se perder o computador.
                    </p>
                </>
            )}

            <Dialog open={creating} onOpenChange={setCreating}>
                <DialogContent className="max-w-lg">
                    <NewToken state={state} onClose={() => setCreating(false)} />
                </DialogContent>
            </Dialog>

            <Dialog open={revoking !== null} onOpenChange={(open) => !open && setRevoking(null)}>
                <DialogContent className="max-w-md">
                    {revoking && <RevokeToken token={revoking} onClose={() => setRevoking(null)} />}
                </DialogContent>
            </Dialog>
        </div>
    );
}

function NewToken({ state, onClose }: { state: ClaudeState; onClose: () => void }) {
    const [token, setToken] = useState<string | null>(null);
    const [failed, setFailed] = useState(false);
    const { data, setData, post, processing, errors, reset } = useHttp<
        { name: string; can_write: boolean; password: string },
        { token: string }
    >({ name: '', can_write: false, password: '' });

    async function submit(event: React.FormEvent) {
        event.preventDefault();
        setFailed(false);

        try {
            await post('/settings/mcp-tokens', {
                onSuccess: (issued) => {
                    setToken(issued.token);
                    router.reload({ only: ['claude'] });
                },
                onHttpException: () => setFailed(true),
                onNetworkError: () => setFailed(true),
                onFinish: () => reset('password'),
            });
        } catch {
            // The callbacks above and the field errors already say what went wrong.
        }
    }

    if (token) {
        return <IssuedToken token={token} endpoint={state.endpoint} onClose={onClose} />;
    }

    return (
        <form onSubmit={submit} className="space-y-6">
            <Heading title="Criar token">
                O token vale por {state.validForDays} dias. Você pode revogá-lo a qualquer momento.
            </Heading>

            <Field>
                <Label htmlFor="mcp-token-name">Nome</Label>
                <Input
                    id="mcp-token-name"
                    value={data.name}
                    onChange={(event) => setData('name', event.target.value)}
                    placeholder="Ex.: MacBook do consultório"
                    maxLength={100}
                    invalid={!!errors.name}
                    required
                />
                <FieldError>{errors.name}</FieldError>
            </Field>

            <Field>
                <Label htmlFor="mcp-token-access">Acesso</Label>
                <Select
                    id="mcp-token-access"
                    value={data.can_write ? 'write' : 'read'}
                    onChange={(event) => setData('can_write', event.target.value === 'write')}
                >
                    <option value="read">Somente leitura</option>
                    <option value="write">Leitura e escrita</option>
                </Select>
            </Field>

            <Field>
                <Label htmlFor="mcp-token-password">Sua senha</Label>
                <PasswordInput
                    id="mcp-token-password"
                    value={data.password}
                    onChange={(event) => setData('password', event.target.value)}
                    autoComplete="current-password"
                    invalid={!!errors.password}
                    required
                />
                <FieldError>{errors.password}</FieldError>
            </Field>

            {failed && <FieldError>Não foi possível criar o token. Aguarde um minuto e tente novamente.</FieldError>}

            <div className="flex justify-end gap-2">
                <button type="button" onClick={onClose} className={ghostButton}>
                    Cancelar
                </button>
                <PrimaryButton type="submit" disabled={processing}>
                    Criar token
                </PrimaryButton>
            </div>
        </form>
    );
}

function IssuedToken({ token, endpoint, onClose }: { token: string; endpoint: string; onClose: () => void }) {
    const command = `claude mcp add --transport http visocare ${endpoint} --header "Authorization: Bearer ${token}"`;

    return (
        <div className="space-y-6">
            <Heading title="Token criado">Copie agora: por segurança, o token não será mostrado de novo.</Heading>

            <CopyBlock label="Comando para o Claude Code" value={command} />
            <CopyBlock label="Somente o token" value={token} />

            <div className="flex justify-end">
                <PrimaryButton onClick={onClose}>Já copiei</PrimaryButton>
            </div>
        </div>
    );
}

function CopyBlock({ label, value }: { label: string; value: string }) {
    const [status, setStatus] = useState<'idle' | 'copied' | 'failed'>('idle');

    async function copy() {
        try {
            await navigator.clipboard.writeText(value);
            setStatus('copied');
        } catch {
            setStatus('failed');
        }
    }

    return (
        <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
                <p className="text-sm font-medium text-zinc-800">{label}</p>
                <button type="button" onClick={copy} aria-label={`Copiar: ${label}`} className={ghostButton}>
                    <span aria-live="polite">
                        {status === 'copied' ? 'Copiado' : status === 'failed' ? 'Selecione e copie' : 'Copiar'}
                    </span>
                </button>
            </div>
            <code className="block rounded-lg bg-zinc-100 p-3 text-xs break-all text-zinc-700 select-all">{value}</code>
        </div>
    );
}

function RevokeToken({ token, onClose }: { token: Token; onClose: () => void }) {
    const [processing, setProcessing] = useState(false);

    function revoke() {
        router.delete(`/settings/mcp-tokens/${token.id}`, {
            preserveScroll: true,
            preserveState: true,
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onSuccess: onClose,
        });
    }

    return (
        <div className="space-y-6">
            <Heading title="Revogar token?">
                O Claude deixa de acessar sua conta com o token &quot;{token.name}&quot; imediatamente. Não é possível
                desfazer.
            </Heading>

            <div className="flex justify-end gap-2">
                <button type="button" onClick={onClose} className={ghostButton}>
                    Cancelar
                </button>
                <button type="button" onClick={revoke} disabled={processing} className={dangerButton}>
                    Revogar
                </button>
            </div>
        </div>
    );
}

function Heading({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div className="space-y-2">
            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">{title}</DialogTitle>
            <DialogDescription className="text-sm text-zinc-500">{children}</DialogDescription>
        </div>
    );
}
