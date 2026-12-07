import { router, useForm } from '@inertiajs/react';
import { Link2, LoaderCircle, LockKeyhole, LockKeyholeOpen, RefreshCw, Sparkles, SquarePen } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { Field, FieldError, Input, Label, PrimaryButton, Select } from '@/components/form';
import { WhatsAppIcon } from '@/components/icons';
import { Pagination, type PaginationLink } from '@/components/pagination';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import AppLayout from '@/layouts/app';
import { formatPhone } from '@/lib/masks';

interface UserRow {
    id: number;
    name: string;
    email: string;
    initials: string;
    isAdmin: boolean;
    isBetaTester: boolean;
    isDisabled: boolean;
    canToggleBetaTester: boolean;
    canToggleDisabled: boolean;
}

interface InvitationRow {
    id: number;
    recipientName: string;
    recipientEmail: string;
    phone: string | null;
    sentAt: string | null;
    expiresAt: string | null;
    isExpired: boolean;
    statusLabel: string;
    canResend: boolean;
}

interface Props {
    users: UserRow[];
    invitations: {
        data: InvitationRow[];
        links: PaginationLink[];
    };
}

const tones = {
    rose: 'bg-rose-400/20 text-rose-700',
    zinc: 'bg-zinc-400/20 text-zinc-700',
    red: 'bg-red-400/20 text-red-700',
    green: 'bg-green-400/20 text-green-800',
    amber: 'bg-amber-400/25 text-amber-700',
} as const;

const invitationColumns = 'md:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)_minmax(0,1fr)_auto_auto]';
const mobileLabel = 'text-xs font-semibold tracking-wide text-zinc-400 uppercase md:hidden';

export default function Users({ users, invitations }: Props) {
    const [inviting, setInviting] = useState(false);
    const [editing, setEditing] = useState<InvitationRow | null>(null);

    return (
        <AppLayout current="usuarios">
            <div className="space-y-6 px-4 py-6 lg:px-0">
                <div className="flex items-center justify-between">
                    <div>
                        <h1 className="text-xl font-semibold text-[#2C2C2C]">Usuários</h1>
                        <p className="mt-0.5 text-sm text-zinc-400">
                            {users.length} {users.length === 1 ? 'usuário' : 'usuários'}
                        </p>
                    </div>
                    <button
                        type="button"
                        onClick={() => setInviting(true)}
                        className="inline-flex h-10 items-center gap-2 rounded-lg bg-deep-rose px-4 text-sm font-medium text-white disabled:cursor-not-allowed disabled:opacity-50"
                    >
                        <Link2 aria-hidden="true" className="size-4" />
                        Gerar Convite
                    </button>
                </div>

                <div className="space-y-2">
                    {users.map((user) => (
                        <UserCard key={user.id} user={user} />
                    ))}
                </div>

                <section className="space-y-3">
                    <div>
                        <h2 className="text-lg font-semibold text-[#2C2C2C]">Convites enviados</h2>
                        <p className="mt-0.5 text-sm text-zinc-500">
                            Histórico de envios realizados pelos administradores.
                        </p>
                    </div>

                    {invitations.data.length === 0 ? (
                        <div className="rounded-2xl border border-zinc-100 bg-white px-4 py-10 text-center text-sm text-zinc-500 shadow-sm">
                            Nenhum convite enviado ainda.
                        </div>
                    ) : (
                        <>
                            <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                                <div
                                    className={`hidden gap-4 border-b border-zinc-100 bg-zinc-50 px-4 py-3 text-xs font-semibold tracking-wide text-zinc-500 uppercase md:grid ${invitationColumns}`}
                                >
                                    <span>Destinatário</span>
                                    <span>Enviado em</span>
                                    <span>Expira em</span>
                                    <span>Status</span>
                                    <span>Ação</span>
                                </div>

                                <div className="divide-y divide-zinc-100">
                                    {invitations.data.map((invitation) => (
                                        <InvitationLine
                                            key={invitation.id}
                                            invitation={invitation}
                                            onEdit={() => setEditing(invitation)}
                                        />
                                    ))}
                                </div>
                            </div>

                            <Pagination links={invitations.links} />
                        </>
                    )}
                </section>

                <InviteDialog open={inviting} onClose={() => setInviting(false)} />
                <EditInvitationDialog invitation={editing} onClose={() => setEditing(null)} />
            </div>
        </AppLayout>
    );
}

function UserCard({ user }: { user: UserRow }) {
    const options = { preserveScroll: true };
    const betaLabel = user.isBetaTester ? 'Remover do programa beta' : 'Marcar como beta tester';
    const disableLabel = user.isDisabled ? 'Reativar usuário' : 'Desativar usuário';

    function toggleBetaTester() {
        const url = `/admin/users/${user.id}/beta-tester`;

        if (user.isBetaTester) {
            router.delete(url, options);
        } else {
            router.post(url, {}, options);
        }
    }

    function toggleDisabled() {
        const url = `/admin/users/${user.id}/suspension`;

        if (user.isDisabled) {
            router.delete(url, options);
        } else {
            router.post(url, {}, options);
        }
    }

    return (
        <div className="flex items-center gap-3 rounded-2xl border border-zinc-100 bg-white px-4 py-3 shadow-sm">
            <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-rose-quartz text-xs font-semibold text-deep-rose">
                {user.initials}
            </span>

            <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium text-[#2C2C2C]">{user.name}</p>
                <p className="truncate text-xs text-zinc-400">{user.email}</p>
            </div>

            <div className="flex shrink-0 items-center gap-2">
                {user.isAdmin ? <Tag tone="rose">Admin</Tag> : <Tag tone="zinc">Profissional</Tag>}
                {user.isBetaTester && <Tag tone="rose">Beta tester</Tag>}
                {user.isDisabled ? <Tag tone="red">Desativado</Tag> : <Tag tone="green">Ativo</Tag>}

                {user.canToggleBetaTester && (
                    <IconButton label={betaLabel} onClick={toggleBetaTester}>
                        <Sparkles aria-hidden="true" className="size-4" />
                    </IconButton>
                )}

                {user.canToggleDisabled && (
                    <IconButton label={disableLabel} onClick={toggleDisabled}>
                        {user.isDisabled ? (
                            <LockKeyholeOpen aria-hidden="true" className="size-4" />
                        ) : (
                            <LockKeyhole aria-hidden="true" className="size-4" />
                        )}
                    </IconButton>
                )}
            </div>
        </div>
    );
}

function InvitationLine({ invitation, onEdit }: { invitation: InvitationRow; onEdit: () => void }) {
    const [resending, setResending] = useState(false);

    function resend() {
        router.post(
            `/admin/invitations/${invitation.id}/resend`,
            {},
            {
                preserveScroll: true,
                onStart: () => setResending(true),
                onFinish: () => setResending(false),
            },
        );
    }

    return (
        <div className={`grid gap-3 px-4 py-4 text-sm md:items-center md:gap-4 ${invitationColumns}`}>
            <div className="min-w-0">
                <span className={mobileLabel}>Destinatário</span>
                <p className="font-medium break-words text-[#2C2C2C]">{invitation.recipientName}</p>
                <p className="text-xs break-all text-zinc-500">{invitation.recipientEmail}</p>
                {invitation.phone && <p className="text-xs text-zinc-500">{invitation.phone}</p>}
            </div>

            <div>
                <span className={mobileLabel}>Enviado em</span>
                <p className="text-zinc-700">{invitation.sentAt}</p>
            </div>

            <div>
                <span className={mobileLabel}>Expira em</span>
                <p className="text-zinc-700">{invitation.expiresAt}</p>
            </div>

            <div className="flex items-center justify-between gap-3 md:justify-start">
                <span className={mobileLabel}>Status</span>
                <Tag tone={invitation.isExpired ? 'amber' : 'green'}>{invitation.statusLabel}</Tag>
            </div>

            <div className="flex items-center justify-between gap-3 md:justify-end">
                <span className={mobileLabel}>Ação</span>
                <div className="flex items-center gap-1">
                    <IconButton label="Editar telefone" onClick={onEdit}>
                        <SquarePen aria-hidden="true" className="size-4" />
                    </IconButton>
                    {!invitation.isExpired && (
                        <a
                            href={`/admin/invitations/${invitation.id}/whatsapp`}
                            target="_blank"
                            rel="noopener noreferrer"
                            title="Enviar convite pelo WhatsApp"
                            aria-label="Enviar convite pelo WhatsApp"
                            className="flex size-8 items-center justify-center rounded-lg text-emerald-600 transition-colors hover:bg-emerald-50 hover:text-emerald-700"
                        >
                            <WhatsAppIcon className="size-4" />
                        </a>
                    )}
                    {invitation.canResend && (
                        <button
                            type="button"
                            onClick={resend}
                            disabled={resending}
                            className="inline-flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-sm font-medium text-zinc-700 transition-colors hover:bg-zinc-100 disabled:opacity-60"
                        >
                            <RefreshCw aria-hidden="true" className={`size-4 ${resending ? 'animate-spin' : ''}`} />
                            Reenviar
                        </button>
                    )}
                </div>
            </div>
        </div>
    );
}

function Tag({ tone, children }: { tone: keyof typeof tones; children: string }) {
    return (
        <span
            className={`inline-flex items-center rounded-md px-2 py-1 text-xs font-medium whitespace-nowrap ${tones[tone]}`}
        >
            {children}
        </span>
    );
}

function IconButton({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
    return (
        <button
            type="button"
            onClick={onClick}
            title={label}
            aria-label={label}
            className="flex size-8 items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-zinc-700"
        >
            {children}
        </button>
    );
}

const dialogClasses =
    'max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-md overflow-y-auto rounded-2xl p-3 sm:w-full sm:p-6';

/** The Livewire "Gerar Link de Convite" modal: mails a signed link to any address. */
function InviteDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
    const form = useForm({ name: '', email: '', phone: '', expiry_hours: '720' });

    function submit(event: FormEvent) {
        event.preventDefault();

        form.post('/admin/invitations', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                onClose();
            },
        });
    }

    return (
        <Dialog
            open={open}
            onOpenChange={(next) => {
                if (!next) {
                    onClose();
                }

                form.clearErrors();
            }}
        >
            <DialogContent className={dialogClasses}>
                <form onSubmit={submit} className="space-y-4">
                    <div>
                        <DialogTitle className="pe-10 text-lg font-semibold text-zinc-800">
                            Gerar Link de Convite
                        </DialogTitle>
                        <DialogDescription className="text-sm text-zinc-500">
                            O link será enviado por e-mail para o convidado.
                        </DialogDescription>
                    </div>

                    <Field>
                        <Label htmlFor="invite-name">Nome do convidado (opcional)</Label>
                        <Input
                            id="invite-name"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            invalid={Boolean(form.errors.name)}
                        />
                        <FieldError>{form.errors.name}</FieldError>
                    </Field>

                    <Field>
                        <Label htmlFor="invite-email">E-mail do convidado</Label>
                        <Input
                            id="invite-email"
                            type="email"
                            required
                            value={form.data.email}
                            onChange={(event) => form.setData('email', event.target.value)}
                            invalid={Boolean(form.errors.email)}
                        />
                        <FieldError>{form.errors.email}</FieldError>
                    </Field>

                    <Field>
                        <Label htmlFor="invite-phone">WhatsApp (opcional)</Label>
                        <Input
                            id="invite-phone"
                            type="tel"
                            inputMode="tel"
                            placeholder="(31) 99999-8888"
                            value={form.data.phone}
                            onChange={(event) => form.setData('phone', formatPhone(event.target.value))}
                            invalid={Boolean(form.errors.phone)}
                        />
                        <FieldError>{form.errors.phone}</FieldError>
                    </Field>

                    <Field>
                        <Label htmlFor="invite-expiry">Validade</Label>
                        <Select
                            id="invite-expiry"
                            value={form.data.expiry_hours}
                            onChange={(event) => form.setData('expiry_hours', event.target.value)}
                        >
                            <option value="24">24 horas</option>
                            <option value="72">72 horas</option>
                            <option value="168">7 dias</option>
                            <option value="720">30 dias</option>
                        </Select>
                    </Field>

                    <div className="flex gap-2">
                        <PrimaryButton
                            type="submit"
                            disabled={form.processing}
                            className="flex shrink-0 items-center gap-2"
                        >
                            {form.processing && <LoaderCircle className="size-4 animate-spin" />}
                            Gerar
                        </PrimaryButton>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}

/** The Livewire "Editar Convite" modal: the WhatsApp number the invite is handed to. */
function EditInvitationDialog({ invitation, onClose }: { invitation: InvitationRow | null; onClose: () => void }) {
    return (
        <Dialog open={invitation !== null} onOpenChange={(open) => !open && onClose()}>
            <DialogContent className={dialogClasses}>
                {invitation && <EditInvitationForm key={invitation.id} invitation={invitation} onSaved={onClose} />}
            </DialogContent>
        </Dialog>
    );
}

function EditInvitationForm({ invitation, onSaved }: { invitation: InvitationRow; onSaved: () => void }) {
    const form = useForm({ phone: invitation.phone ?? '' });

    function submit(event: FormEvent) {
        event.preventDefault();

        form.put(`/admin/invitations/${invitation.id}/phone`, {
            preserveScroll: true,
            onSuccess: onSaved,
        });
    }

    return (
        <form onSubmit={submit} className="space-y-4">
            <div>
                <DialogTitle className="pe-10 text-lg font-semibold text-zinc-800">Editar Convite</DialogTitle>
                <DialogDescription className="text-sm text-zinc-500">
                    Adicione ou atualize o telefone para enviar o convite pelo WhatsApp.
                </DialogDescription>
            </div>

            <Field>
                <Label htmlFor="invitation-phone">WhatsApp</Label>
                <Input
                    id="invitation-phone"
                    type="tel"
                    inputMode="tel"
                    placeholder="(31) 99999-8888"
                    value={form.data.phone}
                    onChange={(event) => form.setData('phone', formatPhone(event.target.value))}
                    invalid={Boolean(form.errors.phone)}
                />
                <FieldError>{form.errors.phone}</FieldError>
            </Field>

            <div className="flex gap-2">
                <PrimaryButton type="submit" disabled={form.processing} className="flex shrink-0 items-center gap-2">
                    {form.processing && <LoaderCircle className="size-4 animate-spin" />}
                    Salvar
                </PrimaryButton>
            </div>
        </form>
    );
}
