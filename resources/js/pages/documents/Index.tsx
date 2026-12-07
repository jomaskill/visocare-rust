import { Link, router } from '@inertiajs/react';
import {
    Banknote,
    Camera,
    ChevronDown,
    CircleCheck,
    ClipboardList,
    FileDown,
    FileText,
    Plus,
    Printer,
    Search,
    Trash2,
    TriangleAlert,
    type LucideIcon,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { EmptyState } from '@/components/empty-state';
import { SigningLinkShare } from '@/components/signing-link-share';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

type Filter = 'all' | 'pending';

type RowIcon = 'anamnese' | 'image_authorization' | 'contract' | 'procedure';

interface Row {
    key: string;
    icon: RowIcon;
    title: string;
    badge: string | null;
    meta: string;
    isPending: boolean;
    href: string | null;
    printUrl: string;
    printTitle: string;
    statusLabel: string;
    deleteUrl: string | null;
    share: Share | null;
}

/** A pending document's share icons; never the link itself. */
interface Share {
    documentType: string;
    modelId: number;
    label: string;
    issuance: string | null;
}

interface Card {
    id: number;
    name: string;
    cpf: string | null;
    initial: string;
    prontuarioUrl: string;
    newContractUrl: string;
    blankContractUrl: string;
    documents: Row[];
    pendingCount: number;
    isPending: boolean;
    statusLabel: string;
    isTourAnchor: boolean;
    isOpen: boolean;
    canShareLinks: boolean;
    patientPhone: string | null;
}

interface Props {
    cards: Card[];
    filters: { search: string; filter: Filter };
}

const rowIcons: Record<RowIcon, LucideIcon> = {
    anamnese: ClipboardList,
    image_authorization: Camera,
    contract: Banknote,
    procedure: FileText,
};

const filterOptions: { value: Filter; label: string }[] = [
    { value: 'all', label: 'Todos' },
    { value: 'pending', label: 'Pendentes' },
];

const cardActionClasses =
    'flex items-center gap-1.5 rounded-lg px-2 py-1.5 text-[11px] font-medium text-zinc-500 transition-colors hover:bg-white hover:text-charcoal';

/** The Livewire `documents` page: every patient's terms and contracts, pending ones first. */
export default function Index({ cards, filters }: Props) {
    const [search, setSearch] = useState(filters.search);
    const [filter, setFilter] = useState<Filter>(filters.filter);

    useFilters(search, filter);

    const sections = [
        { key: 'pending', heading: 'Com pendências', cards: cards.filter((card) => card.isPending) },
        { key: 'settled', heading: 'Sem pendências', cards: cards.filter((card) => !card.isPending) },
    ].filter((section) => section.cards.length > 0);

    return (
        <AppLayout current="documentos">
            <div className="mx-auto max-w-4xl space-y-6 pb-10" data-tour-page="documents">
                <div data-tour="documents-header">
                    <h1 className="font-serif text-2xl font-semibold text-charcoal">Documentos</h1>
                    <p className="mt-0.5 text-sm text-zinc-400">Acompanhe os termos e prontuários dos seus pacientes</p>
                </div>

                <div className="flex flex-col gap-3 sm:flex-row">
                    <div className="relative flex-1" data-tour="documents-search">
                        <Search
                            aria-hidden="true"
                            className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400"
                        />
                        <input
                            type="search"
                            value={search}
                            onChange={(event) => setSearch(event.target.value)}
                            placeholder="Buscar paciente por nome ou CPF…"
                            aria-label="Buscar paciente por nome ou CPF"
                            className="block h-10 w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white ps-9 pe-3 text-base text-zinc-700 shadow-xs placeholder-zinc-400 sm:text-sm [&::-webkit-search-cancel-button]:hidden"
                        />
                    </div>

                    <div
                        className="flex shrink-0 gap-1 self-start rounded-xl border border-zinc-200 bg-white p-1"
                        data-tour="documents-filters"
                    >
                        {filterOptions.map((option) => (
                            <button
                                key={option.value}
                                type="button"
                                onClick={() => setFilter(option.value)}
                                aria-pressed={filter === option.value}
                                className={cn(
                                    'rounded-lg px-4 py-1.5 text-sm font-medium transition-all',
                                    filter === option.value
                                        ? 'bg-[#C18080] text-white shadow-sm'
                                        : 'text-zinc-500 hover:text-charcoal',
                                )}
                            >
                                {option.label}
                            </button>
                        ))}
                    </div>
                </div>

                <div data-tour="documents-list">
                    {cards.length === 0 ? (
                        <Empty search={filters.search} filter={filters.filter} />
                    ) : (
                        <div className="space-y-6">
                            {sections.map((section) => (
                                <section key={section.key}>
                                    <div className="mb-2 flex items-baseline gap-2 px-1">
                                        <h2
                                            className={cn(
                                                'text-xs font-semibold tracking-wide uppercase',
                                                section.key === 'pending' ? 'text-amber-700' : 'text-zinc-400',
                                            )}
                                        >
                                            {section.heading}
                                        </h2>
                                        <span className="text-[10px] text-zinc-400">{section.cards.length}</span>
                                    </div>

                                    <div className="space-y-3">
                                        {section.cards.map((card) => (
                                            <PatientCard key={card.id} card={card} />
                                        ))}
                                    </div>
                                </section>
                            ))}
                        </div>
                    )}
                </div>
            </div>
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
                '/documents',
                { busca: search || undefined, filtro: filter === 'all' ? undefined : filter },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);

        return () => window.clearTimeout(timeout);
    }, [search, filter]);
}

function PatientCard({ card }: { card: Card }) {
    return (
        <details
            className="group overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
            open={card.isOpen}
        >
            {/* The patient summary is the only aggregate status signal on the page. */}
            <summary className="flex cursor-pointer list-none items-center gap-3 px-4 py-3.5 transition-colors marker:hidden hover:bg-zinc-50/70 sm:px-5 [&::-webkit-details-marker]:hidden">
                <div className="flex size-8 shrink-0 items-center justify-center rounded-full border border-[#DBCAC5] bg-[#FAF5F5] text-sm font-semibold text-[#C18080]">
                    {card.initial}
                </div>
                <div className="min-w-0 flex-1">
                    <p className="truncate text-sm font-semibold text-charcoal">{card.name}</p>
                    {card.cpf && <p className="text-xs text-zinc-400">{card.cpf}</p>}
                </div>
                <span
                    className={cn(
                        'shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-medium whitespace-nowrap',
                        card.isPending
                            ? 'border-amber-200 bg-amber-50 text-amber-700'
                            : 'border-[#DBCAC5] bg-[#FAF5F5] text-[#A08480]',
                    )}
                >
                    {card.statusLabel}
                </span>
                <span className="flex size-8 shrink-0 items-center justify-center rounded-lg text-zinc-300">
                    <ChevronDown aria-hidden="true" className="size-4 transition-transform group-open:rotate-180" />
                </span>
            </summary>

            {!card.canShareLinks && card.isPending && (
                // Said once per card: every row below would otherwise need it.
                <p
                    role="note"
                    className="flex items-start gap-1.5 border-t border-zinc-50 bg-amber-50/60 px-4 py-2 text-[11px] text-amber-800 sm:px-5"
                >
                    <TriangleAlert aria-hidden="true" className="mt-px size-3.5 shrink-0 text-amber-600" />
                    Complete o CPF e a data de nascimento do paciente para poder enviar um link de assinatura.
                </p>
            )}

            <div
                className="divide-y divide-zinc-50 border-t border-zinc-50"
                data-tour={card.isTourAnchor ? 'documents-rows' : undefined}
            >
                {card.documents.map((row) => (
                    <DocumentRow key={row.key} row={row} card={card} />
                ))}
            </div>

            {/* Card actions live here, not in the summary: a summary may not hold nested controls. */}
            <div className="flex flex-wrap items-center gap-2 border-t border-zinc-50 bg-[#FAF5F5]/40 px-4 py-3 sm:px-5">
                <Link href={card.prontuarioUrl} className={cardActionClasses}>
                    <FileDown aria-hidden="true" className="size-4" />
                    Prontuário
                </Link>
                <a
                    href={card.blankContractUrl}
                    target="_blank"
                    rel="noopener"
                    title="Imprimir contrato em branco"
                    className={cardActionClasses}
                >
                    <Printer aria-hidden="true" className="size-4" />
                    Contrato em branco
                </a>
                <Link
                    href={card.newContractUrl}
                    title="Criar novo contrato"
                    className="ml-auto flex items-center gap-1.5 rounded-lg bg-[#C18080] px-3 py-1.5 text-[11px] font-medium text-white transition-colors hover:bg-[#a06060]"
                >
                    <Plus aria-hidden="true" className="size-4" />
                    Novo contrato
                </Link>
            </div>
        </details>
    );
}

function DocumentRow({ row, card }: { row: Row; card: Card }) {
    const Icon = rowIcons[row.icon];

    const content = (
        <>
            <div
                className={cn(
                    'flex size-7 shrink-0 items-center justify-center rounded-full',
                    row.isPending ? 'bg-amber-50' : 'bg-[#FAF5F5]',
                )}
            >
                <Icon
                    aria-hidden="true"
                    className={cn('size-3.5', row.isPending ? 'text-amber-600' : 'text-[#A08480]')}
                />
            </div>

            <div className="min-w-0 flex-1">
                <div className="flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5">
                    <p className="line-clamp-2 text-xs font-medium break-words hyphens-auto text-charcoal">
                        {row.title}
                    </p>
                    {row.badge && (
                        <span className="shrink-0 rounded-full bg-[#FAF5F5] px-1.5 py-0.5 text-[9px] font-medium whitespace-nowrap text-zinc-500">
                            {row.badge}
                        </span>
                    )}
                </div>
                <p className="mt-0.5 line-clamp-2 text-[10px] text-zinc-400">{row.meta}</p>
            </div>
        </>
    );

    function destroy(url: string) {
        if (
            window.confirm(
                'Excluir este contrato? Ele ainda não foi assinado e o link de assinatura deixará de funcionar.',
            )
        ) {
            router.delete(url, { preserveScroll: true });
        }
    }

    return (
        <div className="flex items-center gap-2 px-4 py-3 transition-colors hover:bg-zinc-50/70 sm:px-5">
            {row.href ? (
                <Link href={row.href} className="flex min-w-0 flex-1 items-center gap-3">
                    {content}
                </Link>
            ) : (
                <div className="flex min-w-0 flex-1 items-center gap-3">{content}</div>
            )}

            <div className="flex shrink-0 flex-nowrap items-center gap-0.5 sm:gap-1.5">
                {row.deleteUrl && (
                    <button
                        type="button"
                        onClick={() => destroy(row.deleteUrl!)}
                        aria-label="Excluir contrato"
                        title="Excluir contrato"
                        className="inline-flex size-8 cursor-pointer items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-red-50 hover:text-red-500"
                    >
                        <Trash2 aria-hidden="true" className="size-4" />
                    </button>
                )}

                {row.share && (
                    <SigningLinkShare
                        scope="documents"
                        patientId={card.id}
                        documentType={row.share.documentType}
                        modelId={row.share.modelId}
                        label={row.share.label}
                        issuance={row.share.issuance}
                        canShare={card.canShareLinks}
                        patientPhone={card.patientPhone}
                    />
                )}

                <a
                    href={row.printUrl}
                    target="_blank"
                    rel="noopener"
                    aria-label={row.printTitle}
                    title={row.printTitle}
                    className="inline-flex size-8 items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080]"
                >
                    <Printer aria-hidden="true" className="size-4" />
                </a>

                <span
                    className={cn(
                        'min-w-[3.75rem] rounded-full border px-1.5 py-0.5 text-center text-[10px] font-medium whitespace-nowrap',
                        row.isPending
                            ? 'border-amber-200 bg-amber-50 text-amber-700'
                            : 'border-emerald-200 bg-emerald-50 text-emerald-700',
                    )}
                >
                    {row.statusLabel}
                </span>
            </div>
        </div>
    );
}

function Empty({ search, filter }: { search: string; filter: Filter }) {
    if (search) {
        return (
            <EmptyState
                icon={Search}
                eyebrow="Busca sem resultado"
                title="Nenhum documento encontrado"
                description="Tente buscar por outro nome ou CPF para localizar a documentação do paciente."
            />
        );
    }

    if (filter === 'pending') {
        return (
            <EmptyState
                icon={CircleCheck}
                eyebrow="Documentação em dia"
                title="Nenhuma pendência"
                description="Todos os seus pacientes estão com a documentação organizada neste momento."
            />
        );
    }

    return (
        <EmptyState
            icon={FileText}
            eyebrow="Central de documentos"
            title="Nenhum paciente cadastrado"
            description="Quando houver pacientes, os termos, assinaturas e prontuários aparecerão organizados aqui."
        />
    );
}
