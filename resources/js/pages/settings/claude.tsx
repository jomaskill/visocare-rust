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

/** The access keys a professional connects Claude, or another AI app, to their account with. */
export function ClaudeSection({ state }: { state: ClaudeState }) {
    const [creating, setCreating] = useState(false);
    const [revoking, setRevoking] = useState<Token | null>(null);

    if (!state.available && state.tokens.length === 0) {
        return null;
    }

    return (
        <div id="claude" className="mt-6 space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <div>
                <h2 className="font-serif text-base font-semibold text-charcoal">Claude e outros assistentes de IA</h2>
                <p className="mt-0.5 text-xs text-zinc-400">
                    Peça em uma conversa para ver a agenda, marcar visitas e cadastrar pacientes.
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
                                        {token.canWrite ? 'Consulta e cadastra' : 'Só consulta'}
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
                                aria-label={`Desconectar ${token.name}`}
                                className={ghostButton}
                            >
                                Desconectar
                            </button>
                        </li>
                    ))}
                </ul>
            )}

            {state.available && (
                <>
                    <PrimaryButton onClick={() => setCreating(true)}>Conectar assistente</PrimaryButton>

                    <p className="text-xs text-zinc-500">
                        O que o assistente consulta no VisoCare, inclusive dados de pacientes, é enviado à empresa
                        responsável por ele, como a Anthropic (Claude) ou a OpenAI (Codex). Se perder o computador ou o
                        celular, desconecte-o aqui.
                    </p>
                </>
            )}

            <Dialog open={creating} onOpenChange={setCreating}>
                <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-lg overflow-y-auto rounded-2xl p-5 sm:w-full sm:p-6">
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
            <Heading title="Conectar assistente">
                Primeiro criamos uma chave de acesso, que vale por {state.validForDays} dias. Depois mostramos onde
                colá-la. Você pode desconectar a qualquer momento.
            </Heading>

            <Field>
                <Label htmlFor="mcp-token-name">Nome da conexão</Label>
                <Input
                    id="mcp-token-name"
                    value={data.name}
                    onChange={(event) => setData('name', event.target.value)}
                    placeholder="Ex.: Claude do consultório"
                    maxLength={100}
                    invalid={!!errors.name}
                    required
                />
                <FieldError>{errors.name}</FieldError>
            </Field>

            <Field>
                <Label htmlFor="mcp-token-access">O que ele pode fazer</Label>
                <Select
                    id="mcp-token-access"
                    value={data.can_write ? 'write' : 'read'}
                    onChange={(event) => setData('can_write', event.target.value === 'write')}
                >
                    <option value="read">Só consultar</option>
                    <option value="write">Consultar, marcar e cadastrar</option>
                </Select>
            </Field>

            <Field>
                <Label htmlFor="mcp-token-password">Sua senha do VisoCare</Label>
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

            {failed && <FieldError>Não foi possível criar a chave. Aguarde um minuto e tente novamente.</FieldError>}

            <div className="flex justify-end gap-2">
                <button type="button" onClick={onClose} className={ghostButton}>
                    Cancelar
                </button>
                <PrimaryButton type="submit" disabled={processing}>
                    Continuar
                </PrimaryButton>
            </div>
        </form>
    );
}

const apps = [
    { id: 'claude', label: 'Claude' },
    { id: 'agent', label: 'Claude Code ou Codex' },
    { id: 'other', label: 'Outro app' },
] as const;

type App = (typeof apps)[number]['id'];

function IssuedToken({ token, endpoint, onClose }: { token: string; endpoint: string; onClose: () => void }) {
    const [app, setApp] = useState<App>('claude');

    return (
        <div className="min-w-0 space-y-6">
            <Heading title="Agora, no seu assistente">
                Siga os passos antes de fechar: por segurança, a chave não será mostrada de novo.
            </Heading>

            <fieldset>
                <legend className="mb-2 text-sm font-medium text-zinc-800">Qual aplicativo você usa?</legend>
                <div className="flex flex-wrap gap-2">
                    {apps.map(({ id, label }) => (
                        <label
                            key={id}
                            className="cursor-pointer rounded-xl border border-zinc-200 px-4 py-2.5 text-sm font-medium text-zinc-600 transition-colors has-checked:border-deep-rose has-checked:bg-deep-rose has-checked:text-white has-focus-visible:ring-2 has-focus-visible:ring-deep-rose has-focus-visible:ring-offset-2"
                        >
                            <input
                                type="radio"
                                name="mcp-app"
                                value={id}
                                checked={app === id}
                                onChange={() => setApp(id)}
                                className="sr-only"
                            />
                            {label}
                        </label>
                    ))}
                </div>
            </fieldset>

            {app === 'claude' && <ClaudeSteps token={token} endpoint={endpoint} />}
            {app === 'agent' && <AgentSteps token={token} endpoint={endpoint} />}
            {app === 'other' && <OtherSteps token={token} endpoint={endpoint} />}

            <div className="flex justify-end">
                <PrimaryButton onClick={onClose}>Concluir</PrimaryButton>
            </div>
        </div>
    );
}

interface Connection {
    token: string;
    endpoint: string;
}

/** Claude's own connector form, whose connection follows the account to every device. */
function ClaudeSteps({ token, endpoint }: Connection) {
    return (
        <div className="space-y-4">
            <p className="text-sm text-zinc-500">
                Vale para o site, o computador e o celular. Os nomes entre aspas podem aparecer traduzidos.
            </p>

            {!endpoint.startsWith('https://') && (
                <p className="rounded-lg bg-amber-50 p-3 text-xs text-amber-800">
                    Este VisoCare está em um endereço local, que o Claude não alcança pela internet. Aqui, use a opção
                    Claude Code ou Codex.
                </p>
            )}

            <Steps>
                <li>
                    Abra os{' '}
                    <a
                        href="https://claude.ai/customize/connectors"
                        target="_blank"
                        rel="noreferrer"
                        className="font-medium text-deep-rose underline"
                    >
                        conectores do Claude
                    </a>{' '}
                    e entre na sua conta.
                </li>
                <li>Clique em &quot;+ Add&quot; e em &quot;Add custom connector&quot;.</li>
                <li>
                    Dê o nome VisoCare, cole este endereço e clique em &quot;Continue&quot;.
                    <CopyBlock label="Endereço" value={endpoint} />
                </li>
                <li>
                    Em &quot;Sign-in method&quot;, escolha &quot;API key&quot; e cole a chave.
                    <CopyBlock label="Chave de acesso" value={token} />
                </li>
                <li>Em &quot;Send as&quot;, escolha &quot;Authorization: Bearer&quot; e clique em &quot;Add&quot;.</li>
                <TryIt />
            </Steps>

            <p className="text-xs text-zinc-500">
                Use sua conta pessoal do Claude. Em uma conta de equipe, todos os membros agiriam em seu nome.
            </p>
        </div>
    );
}

/** These apps can edit their own settings, so the professional only pastes a request. */
function AgentSteps({ token, endpoint }: Connection) {
    const message = `Conecte o VisoCare a este aplicativo para mim. Não sou da área técnica, então faça a configuração e me explique só o que eu preciso clicar.

É um servidor MCP remoto:
- Nome: visocare
- Tipo: HTTP (streamable HTTP)
- Endereço: ${endpoint}
- Cabeçalho: Authorization: Bearer ${token}

Salve na configuração do meu usuário, para valer em todas as conversas. No Claude Code, use o escopo "user". No Codex, use http_headers em ~/.codex/config.toml. Mantenha os outros servidores que já existirem, não salve a chave em nenhum outro arquivo e não a repita na resposta. No fim, diga como reiniciar o aplicativo.`;

    return (
        <Steps>
            <li>
                Copie esta mensagem.
                <CopyBlock label="Mensagem pronta" value={message} />
            </li>
            <li>Cole em uma conversa nova do aplicativo e envie.</li>
            <li>Se ele pedir permissão para alterar a configuração, autorize.</li>
            <li>Feche o aplicativo e abra de novo.</li>
            <TryIt />
        </Steps>
    );
}

function OtherSteps({ token, endpoint }: Connection) {
    const command = `claude mcp add --scope user --transport http visocare ${endpoint} --header "Authorization: Bearer ${token}"`;

    return (
        <div className="space-y-4">
            <Steps>
                <li>
                    Nas configurações do aplicativo, procure por &quot;MCP&quot;, &quot;Conectores&quot; ou
                    &quot;Integrações&quot; e adicione um servidor. Se pedir o tipo, escolha HTTP.
                </li>
                <li>
                    Cole o endereço.
                    <CopyBlock label="Endereço" value={endpoint} />
                </li>
                <li>
                    Se houver um campo para chave ou &quot;Bearer token&quot;, cole a chave.
                    <CopyBlock label="Chave de acesso" value={token} />
                </li>
                <li>
                    Se ele pedir um cabeçalho (&quot;header&quot;), use o nome Authorization e este valor.
                    <CopyBlock label="Valor do cabeçalho" value={`Bearer ${token}`} />
                </li>
                <TryIt />
            </Steps>

            <p className="text-xs text-zinc-500">
                O aplicativo precisa aceitar servidores MCP com chave de acesso. Os que só aceitam login (OAuth) ainda
                não funcionam.
            </p>

            <details className="text-sm text-zinc-500">
                <summary className="cursor-pointer">Prefere usar o terminal?</summary>
                <CopyBlock label="Comando para o Claude Code" value={command} />
            </details>
        </div>
    );
}

function Steps({ children }: { children: ReactNode }) {
    return (
        <ol className="list-decimal space-y-4 pl-5 text-sm text-zinc-700 marker:font-medium marker:text-deep-rose">
            {children}
        </ol>
    );
}

function TryIt() {
    return <li>Para testar, peça em uma conversa: &quot;Mostre minha agenda de hoje no VisoCare&quot;.</li>;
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
        <div className="mt-1 space-y-1">
            <div className="flex items-center justify-between gap-2">
                <p className="text-xs font-medium text-zinc-800">{label}</p>
                <button type="button" onClick={copy} aria-label={`Copiar: ${label}`} className={ghostButton}>
                    <span aria-live="polite">
                        {status === 'copied' ? 'Copiado' : status === 'failed' ? 'Selecione e copie' : 'Copiar'}
                    </span>
                </button>
            </div>
            <code className="block rounded-lg bg-zinc-100 p-3 max-h-40 overflow-y-auto text-xs wrap-anywhere whitespace-pre-wrap text-zinc-700 select-all">
                {value}
            </code>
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
            <Heading title="Desconectar assistente?">
                &quot;{token.name}&quot; deixa de acessar sua conta imediatamente. Para voltar a usar, será preciso
                conectar de novo.
            </Heading>

            <div className="flex justify-end gap-2">
                <button type="button" onClick={onClose} className={ghostButton}>
                    Cancelar
                </button>
                <button type="button" onClick={revoke} disabled={processing} className={dangerButton}>
                    Desconectar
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
