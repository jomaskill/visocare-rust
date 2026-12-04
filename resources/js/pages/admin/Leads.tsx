import { router } from '@inertiajs/react';
import { Link2, RefreshCw } from 'lucide-react';
import type { ReactNode } from 'react';

import { Pagination, type PaginationLink } from '@/components/pagination';
import AppLayout from '@/layouts/app';

type LeadStatus = 'novo' | 'convidado' | 'cadastrado';

interface LeadRow {
    id: number;
    name: string;
    profession: string;
    whatsapp: string;
    email: string;
    interestedInNudges: boolean;
    createdAt: string | null;
    status: LeadStatus;
    statusLabel: string;
    registeredAt: string | null;
    inviteExpiresAt: string | null;
    inviteIsValid: boolean;
}

interface Props {
    leads: {
        data: LeadRow[];
        links: PaginationLink[];
        total: number;
    };
    status: LeadStatus | null;
}

const statusTones: Record<LeadStatus, string> = {
    cadastrado: 'bg-sky-400/20 text-sky-700',
    convidado: 'bg-green-400/20 text-green-800',
    novo: 'bg-amber-400/25 text-amber-700',
};

const columnHeading = 'px-4 py-3 text-left text-sm font-medium whitespace-nowrap text-zinc-800';
const cell = 'px-4 py-3 text-sm whitespace-nowrap text-zinc-500';
const tag = 'inline-flex items-center rounded-md px-2 py-1 text-xs font-medium whitespace-nowrap';

/**
 * Inviting a lead waits for its own piece, so the row's invite buttons stay
 * disabled until then.
 */
export default function Leads({ leads, status }: Props) {
    function filter(value: string) {
        router.get('/admin/leads', value ? { status: value } : {}, { preserveScroll: true, replace: true });
    }

    return (
        <AppLayout current="leads">
            <div className="space-y-6 px-4 py-6 lg:px-0">
                <div>
                    <h1 className="text-xl font-semibold text-[#2C2C2C]">Leads</h1>
                    <p className="mt-0.5 text-sm text-zinc-400">
                        {leads.total} {leads.total === 1 ? 'lead' : 'leads'}
                    </p>
                </div>

                <div className="flex flex-wrap gap-3">
                    <select
                        value={status ?? ''}
                        onChange={(event) => filter(event.target.value)}
                        aria-label="Filtrar por status"
                        className="block h-10 w-44 appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-base text-zinc-700 shadow-xs sm:text-sm"
                    >
                        <option value="">Todos</option>
                        <option value="novo">Novo</option>
                        <option value="convidado">Convidado</option>
                        <option value="cadastrado">Cadastrado</option>
                    </select>
                </div>

                {leads.data.length === 0 ? (
                    <div className="rounded-2xl border border-zinc-100 bg-white px-4 py-10 text-center text-sm text-zinc-400 shadow-sm">
                        {status === null ? 'Nenhum lead por aqui ainda.' : 'Nenhum lead com esse status.'}
                    </div>
                ) : (
                    <>
                        <div className="overflow-x-auto rounded-2xl border border-zinc-100 bg-white shadow-sm">
                            <table className="w-full">
                                <thead>
                                    <tr className="border-b border-zinc-100">
                                        <th className={columnHeading}>Nome</th>
                                        <th className={columnHeading}>Profissão</th>
                                        <th className={columnHeading}>WhatsApp</th>
                                        <th className={columnHeading}>E-mail</th>
                                        <th className={columnHeading}>Interesse</th>
                                        <th className={columnHeading}>Criado em</th>
                                        <th className={columnHeading}>Status</th>
                                        <th className={columnHeading}>Ações</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-zinc-100">
                                    {leads.data.map((lead) => (
                                        <LeadLine key={lead.id} lead={lead} />
                                    ))}
                                </tbody>
                            </table>
                        </div>

                        <Pagination links={leads.links} />
                    </>
                )}
            </div>
        </AppLayout>
    );
}

function LeadLine({ lead }: { lead: LeadRow }) {
    return (
        <tr data-lead-id={lead.id} data-status={lead.status}>
            <td className={`${cell} font-medium text-zinc-800`}>{lead.name}</td>
            <td className={cell}>{lead.profession}</td>
            <td className={cell}>{lead.whatsapp}</td>
            <td className={cell}>{lead.email}</td>
            <td className={cell}>
                {lead.interestedInNudges ? (
                    <span className={`${tag} bg-rose-400/20 text-rose-700`}>Lembretes</span>
                ) : (
                    <span className="text-zinc-400">&mdash;</span>
                )}
            </td>
            <td className={cell}>{lead.createdAt}</td>
            <td className={cell}>
                <div className="flex flex-col items-start gap-1">
                    <span className={`${tag} ${statusTones[lead.status]}`}>{lead.statusLabel}</span>
                    <InviteNote lead={lead} />
                </div>
            </td>
            <td className={cell}>
                {lead.status !== 'cadastrado' && (
                    <div className="flex items-center gap-1">
                        <InviteButton icon={<Link2 aria-hidden="true" className="size-4" />}>
                            Gerar convite
                        </InviteButton>
                        {lead.inviteExpiresAt && (
                            <InviteButton icon={<RefreshCw aria-hidden="true" className="size-4" />}>
                                Reenviar convite
                            </InviteButton>
                        )}
                    </div>
                )}
            </td>
        </tr>
    );
}

function InviteNote({ lead }: { lead: LeadRow }) {
    if (lead.registeredAt) {
        return <span className="text-xs text-sky-600">Conta criada em {lead.registeredAt}</span>;
    }

    if (!lead.inviteExpiresAt) {
        return null;
    }

    return lead.inviteIsValid ? (
        <span className="text-xs text-emerald-600">Convite válido até {lead.inviteExpiresAt}</span>
    ) : (
        <span className="text-xs text-amber-600">Convite expirado em {lead.inviteExpiresAt}</span>
    );
}

function InviteButton({ icon, children }: { icon: ReactNode; children: string }) {
    return (
        <button
            type="button"
            disabled
            className="inline-flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-sm font-medium text-zinc-500 disabled:cursor-not-allowed disabled:opacity-50"
        >
            {icon}
            {children}
        </button>
    );
}
