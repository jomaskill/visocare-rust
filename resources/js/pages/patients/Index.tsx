import { Link, router } from '@inertiajs/react';
import {
    Archive,
    CalendarDays,
    ChevronRight,
    Clock,
    DollarSign,
    FileText,
    Funnel,
    MessageSquareText,
    MessagesSquare,
    Plus,
    RefreshCw,
    Search,
    TriangleAlert,
    Users,
    X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { EmptyState, emptyStateActionClasses } from '@/components/empty-state';
import { WhatsAppIcon } from '@/components/icons';
import { Pagination, type PaginationLink } from '@/components/pagination';
import { ContactDialog } from '@/components/patients/contact-dialog';
import { PatientDialog } from '@/components/patients/patient-dialog';
import { AppointmentForm, type AppointmentFormTarget } from '@/components/scheduling/appointment-form';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

interface PatientRow {
    id: number;
    name: string;
    initial: string;
    phone: string | null;
    followUpStatus: 'a_contatar' | 'aguardando_resposta' | 'sem_interesse';
    followUpLabel: string;
    lastContacted: string | null;
    nextContact: string | null;
    whatsappUrl: string | null;
    returnBadge: { label: string; overdue: boolean; days: number | null; extra: number } | null;
    /** What "Agendar retorno" prefills, when the patient has a return to book. */
    returnBooking: { category: string; scheduledOn: string; scheduledOnLabel: string } | null;
    docsPending: boolean;
    lastProcedure: string | null;
    budgets: number;
}

type FollowUpStatus = PatientRow['followUpStatus'];

type Filter =
    | 'all'
    | 'pending_docs'
    | 'overdue_return'
    | 'active_plan'
    | 'recent_procedure'
    | 'no_recent_activity'
    | 'archived';

interface Props {
    patients: {
        data: PatientRow[];
        links: PaginationLink[];
    };
    filters: {
        search: string;
        filter: Filter;
    };
    followUpStatuses: { value: FollowUpStatus; label: string }[];
    /** The professional's date in Brasília. */
    today: string;
}

const statusTones: Record<FollowUpStatus, string> = {
    a_contatar: 'bg-[#FAF5F5] text-[#C18080]',
    aguardando_resposta: 'bg-amber-50 text-amber-600',
    sem_interesse: 'bg-zinc-100 text-zinc-500',
};

const filterTabs: { value: Filter; label: string }[] = [
    { value: 'all', label: 'Todos' },
    { value: 'pending_docs', label: 'Docs pendentes' },
    { value: 'overdue_return', label: 'Retorno em atraso' },
    { value: 'active_plan', label: 'Com orçamento' },
    { value: 'recent_procedure', label: 'Procedimento recente' },
    { value: 'no_recent_activity', label: 'Sem atividade recente' },
];

export default function Index({ patients, filters, followUpStatuses, today }: Props) {
    const [search, setSearch] = useState(filters.search);
    const [filter, setFilter] = useState<Filter>(filters.filter);
    const [creating, setCreating] = useState(false);
    const [contacting, setContacting] = useState<number | null>(null);
    const [booking, setBooking] = useState<AppointmentFormTarget | null>(null);
    const archived = filters.filter === 'archived';

    useFilters(search, filter);

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-5 pb-6" data-tour-page="patients">
                <div className="flex items-center justify-between" data-tour="patients-header">
                    <div>
                        <h1 className="font-serif text-2xl font-semibold text-charcoal">
                            {archived ? 'Pacientes arquivados' : 'Pacientes'}
                        </h1>
                        <p className="mt-0.5 text-sm text-zinc-400">Gerencie seus pacientes</p>
                    </div>
                    <button
                        type="button"
                        onClick={() => setCreating(true)}
                        data-tour="patients-create"
                        className="flex items-center gap-2 rounded-xl bg-[#C18080] px-4 py-2.5 text-sm font-medium text-white shadow-sm transition-all active:scale-95"
                    >
                        <Plus aria-hidden="true" className="size-4" />
                        Novo
                    </button>
                </div>

                <PatientDialog open={creating} onOpenChange={setCreating} />
                <ContactDialog
                    target={contacting === null ? null : { patientId: contacting }}
                    onClose={() => setContacting(null)}
                />

                <div data-tour="patients-search" className="relative">
                    <Search
                        aria-hidden="true"
                        className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400"
                    />
                    <input
                        type="search"
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        placeholder="Buscar por nome, telefone ou CPF..."
                        aria-label="Buscar pacientes"
                        className="block h-10 w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white ps-9 pe-10 text-base text-zinc-700 shadow-xs placeholder-zinc-400 sm:text-sm [&::-webkit-search-cancel-button]:hidden"
                    />
                    {search && (
                        <button
                            type="button"
                            onClick={() => setSearch('')}
                            aria-label="Limpar busca"
                            className="absolute end-1.5 top-1/2 flex size-8 -translate-y-1/2 items-center justify-center rounded-md text-zinc-400 hover:bg-zinc-800/5 hover:text-zinc-800"
                        >
                            <X aria-hidden="true" className="size-4" />
                        </button>
                    )}
                </div>

                <div className="flex flex-wrap gap-1.5" data-tour="patients-filters">
                    {filterTabs.map((tab) => (
                        <button
                            key={tab.value}
                            type="button"
                            onClick={() => setFilter(tab.value)}
                            aria-pressed={filter === tab.value}
                            className={cn(
                                'rounded-xl px-3 py-1.5 text-xs font-medium transition-all',
                                filter === tab.value
                                    ? 'bg-[#C18080] text-white shadow-sm'
                                    : 'border border-zinc-200 bg-white text-zinc-500 hover:border-muted-beige',
                            )}
                        >
                            {tab.label}
                        </button>
                    ))}
                </div>

                <div className="space-y-3" data-tour="patients-list">
                    {patients.data.length > 0 ? (
                        patients.data.map((patient) => (
                            <PatientCard
                                key={patient.id}
                                patient={patient}
                                archived={archived}
                                followUpStatuses={followUpStatuses}
                                onContact={() => setContacting(patient.id)}
                                onBookReturn={setBooking}
                            />
                        ))
                    ) : (
                        <Empty
                            search={filters.search}
                            filter={filters.filter}
                            onClear={() => setSearch('')}
                            onShowAll={() => setFilter('all')}
                            onCreate={() => setCreating(true)}
                        />
                    )}
                </div>

                <Pagination links={patients.links} />
            </div>

            <AppointmentForm target={booking} today={today} onClose={() => setBooking(null)} />
        </AppLayout>
    );
}

function useFilters(search: string, filter: Filter) {
    const first = useRef(true);

    useEffect(() => {
        if (first.current) {
            first.current = false;
            return;
        }

        const timeout = window.setTimeout(() => {
            router.get(
                '/patients',
                {
                    busca: search || undefined,
                    filtro: filter === 'all' ? undefined : filter,
                },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);

        return () => window.clearTimeout(timeout);
    }, [search, filter]);
}

/** Active patients open their record; archived ones have no page to open. */
function PatientSummary({
    patient,
    archived,
    children,
}: {
    patient: PatientRow;
    archived: boolean;
    children: React.ReactNode;
}) {
    const className = 'flex items-center gap-4 p-4';

    if (archived) {
        return <div className={className}>{children}</div>;
    }

    return (
        <Link href={`/patients/${patient.id}`} className={className}>
            {children}
            <ChevronRight aria-hidden="true" className="size-4 shrink-0 text-zinc-300" />
        </Link>
    );
}

const quickAction = 'inline-flex items-center gap-1 rounded-lg px-3 py-1.5 text-xs font-medium transition-colors';

function PatientCard({
    patient,
    archived,
    followUpStatuses,
    onContact,
    onBookReturn,
}: {
    patient: PatientRow;
    archived: boolean;
    followUpStatuses: Props['followUpStatuses'];
    onContact: () => void;
    onBookReturn: (target: AppointmentFormTarget) => void;
}) {
    const { returnBooking } = patient;

    function setFollowUp(status: FollowUpStatus) {
        router.put(`/patients/${patient.id}/follow-up`, { status }, { preserveScroll: true });
    }

    return (
        <div className="rounded-2xl border border-zinc-100 bg-white shadow-sm transition-all hover:border-muted-beige hover:shadow-md">
            <PatientSummary patient={patient} archived={archived}>
                <div className="flex size-11 shrink-0 items-center justify-center rounded-full border border-muted-beige bg-[#FAF5F5]">
                    <span className="text-sm font-semibold text-[#C18080]">{patient.initial}</span>
                </div>

                <div className="min-w-0 flex-1">
                    <p className="truncate font-medium text-charcoal">{patient.name}</p>
                    {patient.phone && <p className="truncate text-xs text-zinc-400">{patient.phone}</p>}

                    <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
                        <span
                            data-follow-up-status={patient.followUpStatus}
                            className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium ${statusTones[patient.followUpStatus]}`}
                        >
                            <MessagesSquare aria-hidden="true" className="size-2.5" />
                            {patient.followUpLabel}
                        </span>
                        <PatientBadges patient={patient} />
                    </div>

                    {(patient.lastContacted || patient.nextContact) && (
                        <p className="mt-1 flex flex-wrap items-center gap-x-2 text-[10px] text-zinc-400">
                            {patient.lastContacted && <span>Último contato: {patient.lastContacted}</span>}
                            {patient.nextContact && <span>Próximo contato: {patient.nextContact}</span>}
                        </p>
                    )}
                </div>
            </PatientSummary>

            {archived && (
                <div className="border-t border-zinc-50 px-4 py-2">
                    <a
                        href={`/patients/${patient.id}/dossier`}
                        className={`${quickAction} bg-zinc-50 text-zinc-600 hover:bg-zinc-100`}
                    >
                        <FileText aria-hidden="true" className="size-3" />
                        Baixar dossiê
                    </a>
                </div>
            )}

            {!archived && (
                <div className="flex flex-wrap gap-1.5 border-t border-zinc-50 px-4 py-2">
                    <button
                        type="button"
                        onClick={onContact}
                        className={`${quickAction} bg-[#FAF5F5] text-[#C18080] hover:bg-[#F3ECEC]`}
                    >
                        <MessageSquareText aria-hidden="true" className="size-3" />
                        Registrar contato
                    </button>
                    {patient.whatsappUrl && (
                        <a
                            href={patient.whatsappUrl}
                            target="_blank"
                            rel="noopener"
                            className={`${quickAction} bg-emerald-50 text-emerald-600 hover:bg-emerald-100`}
                        >
                            <WhatsAppIcon className="size-3" />
                            WhatsApp
                        </a>
                    )}
                    {returnBooking && (
                        <button
                            type="button"
                            onClick={() =>
                                onBookReturn({
                                    patient: { id: patient.id, name: patient.name },
                                    category: returnBooking.category,
                                    visitType: 'retorno',
                                    scheduledOn: returnBooking.scheduledOn,
                                })
                            }
                            aria-label={`Agendar retorno de ${patient.name} para ${returnBooking.scheduledOnLabel}`}
                            className={`${quickAction} bg-zinc-50 text-zinc-500 hover:bg-zinc-100`}
                        >
                            <CalendarDays aria-hidden="true" className="size-3" />
                            Agendar retorno
                        </button>
                    )}
                    <DropdownMenu>
                        <DropdownMenuTrigger asChild>
                            <button
                                type="button"
                                className={`${quickAction} bg-zinc-50 text-zinc-500 hover:bg-zinc-100`}
                            >
                                <RefreshCw aria-hidden="true" className="size-3" />
                                Mudar estado
                            </button>
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="start">
                            {followUpStatuses.map((status) => (
                                <DropdownMenuItem key={status.value} onSelect={() => setFollowUp(status.value)}>
                                    {status.label}
                                </DropdownMenuItem>
                            ))}
                        </DropdownMenuContent>
                    </DropdownMenu>
                    <Link
                        href={`/patients/${patient.id}/procedures/create`}
                        className={`${quickAction} bg-[#FAF5F5] text-[#C18080] hover:bg-[#F3ECEC]`}
                    >
                        <Plus aria-hidden="true" className="size-3" />
                        Procedimento
                    </Link>
                    <Link
                        href={`/patients/${patient.id}/agreements`}
                        className={`${quickAction} bg-zinc-50 text-zinc-500 hover:bg-zinc-100`}
                    >
                        <FileText aria-hidden="true" className="size-3" />
                        Documentos
                    </Link>
                    <Link
                        href={`/treatment-plans/create?paciente=${patient.id}`}
                        className={`${quickAction} bg-zinc-50 text-zinc-500 hover:bg-zinc-100`}
                    >
                        <DollarSign aria-hidden="true" className="size-3" />
                        Orçamento
                    </Link>
                </div>
            )}
        </div>
    );
}

const badge = 'inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium';

function PatientBadges({ patient }: { patient: PatientRow }) {
    const { returnBadge, budgets } = patient;

    return (
        <>
            {returnBadge &&
                (returnBadge.overdue ? (
                    <span className={`${badge} bg-red-50 text-red-500`}>
                        <Clock aria-hidden="true" className="size-2.5" />
                        {returnBadge.days}d em atraso
                    </span>
                ) : (
                    <span className={`${badge} bg-[#FAF5F5] text-[#C18080]`}>
                        <RefreshCw aria-hidden="true" className="size-2.5" />
                        Retorno {returnBadge.label}
                    </span>
                ))}

            {returnBadge && returnBadge.extra > 0 && (
                <span
                    aria-label={`Mais ${returnBadge.extra} ${returnBadge.extra === 1 ? 'categoria' : 'categorias'} em atraso`}
                    className="inline-flex items-center rounded-lg bg-[#FAF5F5] px-3 py-1.5 text-xs font-medium text-[#C18080]"
                >
                    +{returnBadge.extra}
                </span>
            )}

            {patient.docsPending && (
                <span className={`${badge} bg-amber-50 text-amber-600`}>
                    <TriangleAlert aria-hidden="true" className="size-2.5" />
                    Docs pendentes
                </span>
            )}

            {patient.lastProcedure && (
                <span className="text-[10px] text-zinc-400">Último: {patient.lastProcedure}</span>
            )}

            {budgets > 0 && (
                <span className={`${badge} bg-zinc-100 text-zinc-500`}>
                    <DollarSign aria-hidden="true" className="size-2.5" />
                    {budgets} {budgets === 1 ? 'orçamento' : 'orçamentos'}
                </span>
            )}
        </>
    );
}

function Empty({
    search,
    filter,
    onClear,
    onShowAll,
    onCreate,
}: {
    search: string;
    filter: Filter;
    onClear: () => void;
    onShowAll: () => void;
    onCreate: () => void;
}) {
    if (search) {
        return (
            <EmptyState
                icon={Search}
                eyebrow="Busca sem resultado"
                title="Nenhum paciente por aqui"
                description="Não encontramos pacientes com esse termo. Limpe a busca para voltar à sua lista completa."
            >
                <button type="button" onClick={onClear} className={emptyStateActionClasses}>
                    <X aria-hidden="true" className="size-4" />
                    Limpar busca
                </button>
            </EmptyState>
        );
    }

    if (filter !== 'all') {
        return (
            <EmptyState
                icon={filter === 'archived' ? Archive : Funnel}
                eyebrow="Filtro aplicado"
                title="Nada neste recorte"
                description="Seus pacientes continuam organizados. Volte à visão geral para consultar a lista completa."
            >
                <button type="button" onClick={onShowAll} className={emptyStateActionClasses}>
                    <Users aria-hidden="true" className="size-4" />
                    Ver todos os pacientes
                </button>
            </EmptyState>
        );
    }

    return (
        <EmptyState
            icon={Users}
            eyebrow="Seu cuidado começa aqui"
            title="Cadastre seu primeiro paciente"
            description="Crie um prontuário organizado para reunir procedimentos, fotos, documentos e planos de tratamento."
        >
            <button type="button" onClick={onCreate} className={emptyStateActionClasses}>
                <Plus aria-hidden="true" className="size-4" />
                Cadastrar primeiro paciente
            </button>
        </EmptyState>
    );
}
