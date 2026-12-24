import { Link, router } from '@inertiajs/react';
import {
    Archive,
    CheckCircle,
    Copy,
    Download,
    EllipsisVertical,
    Link as LinkIcon,
    Filter,
    LayoutGrid,
    MessageSquareMore,
    Pencil,
    Plus,
    Search,
    Send,
    Trash2,
    UserPlus,
    X,
    XCircle,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';

import { EmptyState, emptyStateActionClasses } from '@/components/empty-state';
import { Field, FieldError, Label, Select } from '@/components/form';
import { CurrencyDollarIcon } from '@/components/icons';
import { Pagination, type PaginationLink } from '@/components/pagination';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import AppLayout from '@/layouts/app';

type PlanStatus = 'draft' | 'sent' | 'approved' | 'rejected' | 'archived';

interface PlanRow {
    id: number;
    patientName: string;
    title: string;
    total: string;
    status: PlanStatus;
    statusLabel: string;
    createdOn: string | null;
    whatsappMessage: string;
    publicUrl: string | null;
    /** What the patient did with the shared link. */
    activity: string | null;
}

interface Props {
    plans: {
        data: PlanRow[];
        links: PaginationLink[];
    };
    filters: {
        search: string;
        status: PlanStatus | null;
    };
    statuses: { value: PlanStatus; label: string }[];
    hasPatients: boolean;
    patients: { id: number; name: string }[];
}

const statusTones: Record<PlanStatus, string> = {
    draft: 'bg-zinc-100 text-zinc-500',
    sent: 'bg-blue-100 text-blue-700',
    approved: 'bg-emerald-100 text-emerald-700',
    rejected: 'bg-red-100 text-red-600',
    archived: 'bg-zinc-100 text-zinc-400',
};

const columnHeading = 'px-4 py-3 text-xs font-semibold tracking-wider text-zinc-500 uppercase';

export default function Index({ plans, filters, statuses, hasPatients, patients }: Props) {
    const [search, setSearch] = useState(filters.search);
    const [status, setStatus] = useState(filters.status ?? '');
    const [choosingPatient, setChoosingPatient] = useState(false);

    useFilters(search, status);

    return (
        <AppLayout current="orcamentos">
            <div className="mx-auto max-w-4xl space-y-6 pb-10" data-tour-page="budgets">
                <div className="flex items-center justify-between" data-tour="budgets-header">
                    <div>
                        <h1 className="font-serif text-2xl font-semibold text-charcoal">Orçamentos Visuais</h1>
                        <p className="mt-0.5 text-sm text-zinc-400">Planos de tratamento personalizados</p>
                    </div>
                    <button
                        type="button"
                        onClick={() => setChoosingPatient(true)}
                        data-tour="budgets-create"
                        className="flex items-center gap-2 rounded-xl bg-[#C18080] px-4 py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95"
                    >
                        <Plus aria-hidden="true" className="size-4" />
                        Novo orçamento
                    </button>
                </div>

                <div className="flex flex-wrap gap-3" data-tour="budgets-filters">
                    <div className="relative min-w-48 flex-1" data-tour="budgets-search">
                        <Search
                            aria-hidden="true"
                            className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400"
                        />
                        <input
                            type="search"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            placeholder="Buscar por paciente ou título..."
                            aria-label="Buscar orçamentos"
                            className="block h-10 w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white ps-9 pe-3 text-base text-zinc-700 shadow-xs placeholder-zinc-400 sm:text-sm [&::-webkit-search-cancel-button]:hidden"
                        />
                    </div>
                    <select
                        value={status}
                        onChange={(event) => setStatus(event.target.value)}
                        aria-label="Filtrar por status"
                        className="block h-10 w-44 appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-base text-zinc-700 shadow-xs sm:text-sm"
                    >
                        <option value="">Todos os status</option>
                        {statuses.map((option) => (
                            <option key={option.value} value={option.value}>
                                {option.label}
                            </option>
                        ))}
                    </select>
                </div>

                <div data-tour="budgets-list">
                    {plans.data.length > 0 ? (
                        <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                            <table className="w-full text-sm">
                                <thead>
                                    <tr className="border-b border-zinc-100 bg-zinc-50/50">
                                        <th className={`${columnHeading} text-left`}>Paciente</th>
                                        <th className={`${columnHeading} hidden text-left sm:table-cell`}>Título</th>
                                        <th className={`${columnHeading} text-right`}>Total</th>
                                        <th className={`${columnHeading} hidden text-center md:table-cell`}>Status</th>
                                        <th className={`${columnHeading} hidden text-right lg:table-cell`}>Data</th>
                                        <th className="w-24 px-4 py-3">
                                            <span className="sr-only">Ações</span>
                                        </th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-zinc-100">
                                    {plans.data.map((plan) => (
                                        <PlanTableRow key={plan.id} plan={plan} />
                                    ))}
                                </tbody>
                            </table>

                            {plans.links.length > 3 && (
                                <div className="border-t border-zinc-100 px-4 py-3">
                                    <Pagination links={plans.links} />
                                </div>
                            )}
                        </div>
                    ) : (
                        <Empty
                            search={filters.search}
                            filtered={filters.status !== null}
                            hasPatients={hasPatients}
                            onClearSearch={() => setSearch('')}
                            onClearStatus={() => setStatus('')}
                            onCreate={() => setChoosingPatient(true)}
                        />
                    )}
                </div>
            </div>

            <NewPlanDialog open={choosingPatient} patients={patients} onClose={() => setChoosingPatient(false)} />
        </AppLayout>
    );
}

function useFilters(search: string, status: string) {
    const first = useRef(true);

    useEffect(() => {
        if (first.current) {
            first.current = false;
            return;
        }

        const timeout = window.setTimeout(() => {
            router.get(
                '/treatment-plans',
                { busca: search || undefined, status: status || undefined },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);

        return () => window.clearTimeout(timeout);
    }, [search, status]);
}

function PlanTableRow({ plan }: { plan: PlanRow }) {
    const editUrl = `/treatment-plans/${plan.id}/edit`;

    return (
        <tr
            onClick={() => router.visit(editUrl)}
            onKeyDown={(event) => {
                if (event.target === event.currentTarget && (event.key === 'Enter' || event.key === ' ')) {
                    event.preventDefault();
                    router.visit(editUrl);
                }
            }}
            tabIndex={0}
            role="link"
            aria-label={`Editar orçamento ${plan.title}`}
            className="cursor-pointer transition-colors hover:bg-zinc-50/50 focus-visible:bg-zinc-50 focus-visible:ring-2 focus-visible:ring-[#C18080]/40 focus-visible:outline-none"
        >
            <td className="px-4 py-3">
                <span className="font-medium text-zinc-800">{plan.patientName}</span>
                <span className="mt-1 block truncate text-xs text-zinc-400 sm:hidden">{plan.title}</span>
                {plan.activity && <span className="mt-1 block text-xs text-zinc-500">{plan.activity}</span>}
            </td>
            <td className="hidden max-w-48 truncate px-4 py-3 text-zinc-500 sm:table-cell">{plan.title}</td>
            <td className="px-4 py-3 text-right font-semibold text-[#C18080]">{plan.total}</td>
            <td className="hidden px-4 py-3 text-center md:table-cell">
                <span className={`rounded-full px-2.5 py-1 text-xs font-medium ${statusTones[plan.status]}`}>
                    {plan.statusLabel}
                </span>
            </td>
            <td className="hidden px-4 py-3 text-right text-xs text-zinc-400 lg:table-cell">{plan.createdOn}</td>
            <td
                className="px-4 py-3"
                data-tour="budgets-row-actions"
                onClick={(event) => event.stopPropagation()}
                onKeyDown={(event) => event.stopPropagation()}
            >
                <div className="flex items-center justify-end gap-1">
                    <a
                        href={`/treatment-plans/${plan.id}/pdf`}
                        target="_blank"
                        rel="noopener"
                        aria-label={`Baixar PDF do orçamento ${plan.title}`}
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080]"
                    >
                        <Download aria-hidden="true" className="size-4" />
                    </a>
                    <PlanMenu plan={plan} />
                </div>
            </td>
        </tr>
    );
}

function PlanMenu({ plan }: { plan: PlanRow }) {
    const options = { preserveScroll: true };

    function markStatus(status: PlanStatus) {
        router.put(`/treatment-plans/${plan.id}/status`, { status }, options);
    }

    function remove() {
        if (window.confirm(`Remover '${plan.title}'?`)) {
            router.delete(`/treatment-plans/${plan.id}`, options);
        }
    }

    function copyLink(url: string) {
        void navigator.clipboard?.writeText(url).then(() => toast.success('Link copiado!'));
    }

    function copyWhatsApp() {
        void navigator.clipboard.writeText(plan.whatsappMessage).then(() => toast.success('Mensagem copiada!'));
    }

    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>
                <button
                    type="button"
                    aria-label={`Ações do orçamento ${plan.title}`}
                    className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                >
                    <EllipsisVertical aria-hidden="true" className="size-4" />
                </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
                <DropdownMenuItem asChild>
                    <Link href={`/treatment-plans/${plan.id}/edit`}>
                        <Pencil aria-hidden="true" />
                        Editar
                    </Link>
                </DropdownMenuItem>
                <DropdownMenuItem asChild>
                    <a href={`/treatment-plans/${plan.id}/pdf`} target="_blank" rel="noopener">
                        <Download aria-hidden="true" />
                        PDF
                    </a>
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => router.post(`/treatment-plans/${plan.id}/copies`, {}, options)}>
                    <Copy aria-hidden="true" />
                    Duplicar
                </DropdownMenuItem>
                {plan.publicUrl && (
                    <DropdownMenuItem onSelect={() => copyLink(plan.publicUrl!)}>
                        <LinkIcon aria-hidden="true" />
                        Copiar link
                    </DropdownMenuItem>
                )}
                <DropdownMenuItem onSelect={copyWhatsApp}>
                    <MessageSquareMore aria-hidden="true" />
                    Mensagem WhatsApp
                </DropdownMenuItem>

                <DropdownMenuSeparator />

                {plan.status === 'draft' && (
                    <DropdownMenuItem onSelect={() => markStatus('sent')}>
                        <Send aria-hidden="true" />
                        Marcar como Enviado
                    </DropdownMenuItem>
                )}
                {plan.status === 'sent' && (
                    <>
                        <DropdownMenuItem onSelect={() => markStatus('approved')}>
                            <CheckCircle aria-hidden="true" />
                            Marcar como Aprovado
                        </DropdownMenuItem>
                        <DropdownMenuItem onSelect={() => markStatus('rejected')}>
                            <XCircle aria-hidden="true" />
                            Marcar como Rejeitado
                        </DropdownMenuItem>
                    </>
                )}
                {(plan.status === 'approved' || plan.status === 'rejected') && (
                    <DropdownMenuItem onSelect={() => markStatus('archived')}>
                        <Archive aria-hidden="true" />
                        Arquivar
                    </DropdownMenuItem>
                )}

                <DropdownMenuSeparator />

                <DropdownMenuItem variant="destructive" onSelect={remove}>
                    <Trash2 aria-hidden="true" />
                    Remover
                </DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

function Empty({
    search,
    filtered,
    hasPatients,
    onClearSearch,
    onClearStatus,
    onCreate,
}: {
    search: string;
    filtered: boolean;
    hasPatients: boolean;
    onClearSearch: () => void;
    onClearStatus: () => void;
    onCreate: () => void;
}) {
    if (search) {
        return (
            <EmptyState
                icon={Search}
                eyebrow="Busca sem resultado"
                title="Nenhum orçamento encontrado"
                description="Limpe a busca para rever todos os planos de tratamento já preparados."
            >
                <button type="button" onClick={onClearSearch} className={emptyStateActionClasses}>
                    <X aria-hidden="true" className="size-4" />
                    Limpar busca
                </button>
            </EmptyState>
        );
    }

    if (filtered) {
        return (
            <EmptyState
                icon={Filter}
                eyebrow="Filtro aplicado"
                title="Nenhum orçamento com este status"
                description="Volte à visão completa para acompanhar todos os planos de tratamento."
            >
                <button type="button" onClick={onClearStatus} className={emptyStateActionClasses}>
                    <LayoutGrid aria-hidden="true" className="size-4" />
                    Ver todos os orçamentos
                </button>
            </EmptyState>
        );
    }

    if (!hasPatients) {
        return (
            <EmptyState
                icon={CurrencyDollarIcon}
                eyebrow="Planejamento visual"
                title="Cadastre um paciente primeiro"
                description="Todo orçamento começa no prontuário de um paciente, mantendo propostas e histórico clínico conectados."
            >
                <Link href="/patients" className={emptyStateActionClasses}>
                    <UserPlus aria-hidden="true" className="size-4" />
                    Cadastrar paciente
                </Link>
            </EmptyState>
        );
    }

    return (
        <EmptyState
            icon={CurrencyDollarIcon}
            eyebrow="Planejamento visual"
            title="Crie o primeiro orçamento"
            description="Apresente um plano de tratamento claro, visual e fácil de compartilhar com o paciente."
        >
            <button type="button" onClick={onCreate} className={emptyStateActionClasses}>
                <Plus aria-hidden="true" className="size-4" />
                Criar primeiro orçamento
            </button>
        </EmptyState>
    );
}

/** Every plan starts from a patient, picked here before the marking page opens. */
function NewPlanDialog({
    open,
    patients,
    onClose,
}: {
    open: boolean;
    patients: { id: number; name: string }[];
    onClose: () => void;
}) {
    const [patientId, setPatientId] = useState('');
    const [missing, setMissing] = useState(false);

    function close() {
        setPatientId('');
        setMissing(false);
        onClose();
    }

    function proceed() {
        if (!patientId) {
            setMissing(true);
            return;
        }

        router.get('/treatment-plans/create', { paciente: patientId });
    }

    return (
        <Dialog open={open} onOpenChange={(next) => !next && close()}>
            <DialogContent className="w-[calc(100%-1rem)] max-w-sm rounded-2xl p-6">
                <div className="space-y-5">
                    <div>
                        <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                            Novo Orçamento Visual
                        </DialogTitle>
                        <DialogDescription className="mt-1 text-sm text-zinc-400">
                            Selecione o paciente para este orçamento
                        </DialogDescription>
                    </div>

                    <Field>
                        <Label htmlFor="new-plan-patient">Paciente</Label>
                        <Select
                            id="new-plan-patient"
                            value={patientId}
                            onChange={(event) => {
                                setPatientId(event.target.value);
                                setMissing(false);
                            }}
                            invalid={missing}
                        >
                            <option value="">Selecionar paciente...</option>
                            {patients.map((patient) => (
                                <option key={patient.id} value={patient.id}>
                                    {patient.name}
                                </option>
                            ))}
                        </Select>
                        <FieldError>
                            {missing ? 'É obrigatória a indicação de um valor para o campo paciente.' : undefined}
                        </FieldError>
                    </Field>

                    <div className="flex gap-3 pt-1">
                        <button
                            type="button"
                            onClick={close}
                            className="flex-1 rounded-xl bg-zinc-100 py-2.5 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                        >
                            Cancelar
                        </button>
                        <button
                            type="button"
                            onClick={proceed}
                            className="flex-1 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95"
                        >
                            Continuar
                        </button>
                    </div>
                </div>
            </DialogContent>
        </Dialog>
    );
}
