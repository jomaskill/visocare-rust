import { Link, router } from '@inertiajs/react';
import { ArrowLeftRight, Camera, Images, LayoutGrid, Search, TriangleAlert, Users, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { EmptyState, emptyStateActionClasses } from '@/components/empty-state';
import { PhotoIcon } from '@/components/icons';
import type { PhotoLabel } from '@/components/patients/photo-upload';
import { comparisonPair, PhotoComparison, PhotoGallery, type GalleryPhoto } from '@/components/patients/photo-viewer';
import AppLayout from '@/layouts/app';

type Category =
    | 'toxina_botulinica'
    | 'bio_stimulator'
    | 'lips_filling'
    | 'facial_filling'
    | 'skinbooster'
    | 'microagulhamento'
    | 'pdo_liso'
    | 'pdo_farpado'
    | 'peel'
    | 'laser'
    | 'melasma'
    | 'lipo_enzimatica'
    | 'other';

type Documentation = 'complete' | 'partial' | 'empty';

type Filter = 'all' | 'pending' | 'complete';

interface Slot {
    label: PhotoLabel;
    name: string;
    count: number;
    required: boolean;
    photoUrl: string | null;
}

interface ProcedureRow {
    id: number;
    patientId: number;
    patientName: string;
    patientInitial: string;
    title: string;
    category: Category;
    categoryLabel: string;
    date: string;
    status: Documentation;
    statusLabel: string;
    filledSlots: number;
    requiredSlots: number;
    slots: Slot[];
    photos: GalleryPhoto[];
}

interface Props {
    procedures: ProcedureRow[];
    summary: { total: number; pending: number; complete: number; empty: number };
    filters: { search: string; filter: Filter };
}

const categoryTones: Record<Category, string> = {
    toxina_botulinica: 'bg-purple-100 text-purple-700',
    bio_stimulator: 'bg-green-100 text-green-700',
    lips_filling: 'bg-rose-100 text-rose-700',
    facial_filling: 'bg-pink-100 text-pink-700',
    skinbooster: 'bg-blue-100 text-blue-700',
    microagulhamento: 'bg-teal-100 text-teal-700',
    pdo_liso: 'bg-indigo-100 text-indigo-700',
    pdo_farpado: 'bg-violet-100 text-violet-700',
    peel: 'bg-amber-100 text-amber-700',
    laser: 'bg-orange-100 text-orange-700',
    melasma: 'bg-fuchsia-100 text-fuchsia-700',
    lipo_enzimatica: 'bg-cyan-100 text-cyan-700',
    other: 'bg-gray-100 text-gray-700',
};

const statusTones: Record<Documentation, string> = {
    complete: 'bg-emerald-100 text-emerald-700',
    empty: 'bg-[#FAF5F5] text-[#A08480] border border-[#DBCAC5]',
    partial: 'bg-amber-100 text-amber-700',
};

const filterOptions: { value: Filter; label: string }[] = [
    { value: 'all', label: 'Todos' },
    { value: 'pending', label: 'Pendentes' },
    { value: 'complete', label: 'Completos' },
];

type Viewing = { procedure: ProcedureRow; comparing: boolean; filter: PhotoLabel | 'all' };

/** The Livewire `gallery` page: each procedure's photo documentation as a worklist. */
export default function Index({ procedures, summary, filters }: Props) {
    const [search, setSearch] = useState(filters.search);
    const [filter, setFilter] = useState<Filter>(filters.filter);
    const [viewing, setViewing] = useState<Viewing | null>(null);

    useFilters(search, filter);

    const comparing = viewing?.comparing ? comparisonPair(viewing.procedure.photos) : null;

    return (
        <AppLayout current="fotos">
            <div className="mx-auto max-w-4xl space-y-5 pb-10" data-tour-page="gallery">
                <div className="space-y-3">
                    <div
                        className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between"
                        data-tour="gallery-header"
                    >
                        <div>
                            <h1 className="font-serif text-2xl font-semibold text-charcoal">
                                Documentação fotográfica
                            </h1>
                            <p className="mt-0.5 text-sm text-zinc-400">
                                Veja o que cada procedimento já tem registrado e complete as fotos pendentes.
                            </p>
                        </div>

                        <div className="flex items-center gap-2 pb-1 sm:pb-0" data-tour="gallery-summary">
                            <span className="shrink-0 rounded-full bg-white px-3 py-1 text-xs font-medium text-zinc-500 shadow-sm ring-1 ring-zinc-100">
                                {summary.pending} pendentes
                            </span>
                            <span className="shrink-0 rounded-full bg-white px-3 py-1 text-xs font-medium text-zinc-500 shadow-sm ring-1 ring-zinc-100">
                                {summary.complete} completos
                            </span>
                            {summary.empty > 0 && (
                                <span className="shrink-0 rounded-full bg-[#FAF5F5] px-3 py-1 text-xs font-medium text-[#A08480] ring-1 ring-[#DBCAC5]">
                                    {summary.empty} sem fotos
                                </span>
                            )}
                        </div>
                    </div>

                    <div className="flex flex-col gap-3 sm:flex-row">
                        <div className="relative flex-1" data-tour="gallery-search">
                            <Search
                                aria-hidden="true"
                                className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400"
                            />
                            <input
                                type="search"
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                                placeholder="Buscar paciente ou procedimento..."
                                aria-label="Buscar paciente ou procedimento"
                                className="block h-10 w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white ps-9 pe-3 text-base text-zinc-700 shadow-xs placeholder-zinc-400 sm:text-sm [&::-webkit-search-cancel-button]:hidden"
                            />
                        </div>

                        <div
                            className="flex shrink-0 gap-1 self-start rounded-xl border border-zinc-200 bg-white p-1"
                            data-tour="gallery-filters"
                        >
                            {filterOptions.map((option) => (
                                <button
                                    key={option.value}
                                    type="button"
                                    onClick={() => setFilter(option.value)}
                                    aria-pressed={filter === option.value}
                                    className={`rounded-lg px-3 py-1.5 text-sm font-medium transition-all ${
                                        filter === option.value
                                            ? 'bg-[#C18080] text-white shadow-sm'
                                            : 'text-zinc-500 hover:text-charcoal'
                                    }`}
                                >
                                    {option.label}
                                </button>
                            ))}
                        </div>
                    </div>
                </div>

                <div data-tour="gallery-worklist">
                    {procedures.length > 0 ? (
                        <div className="space-y-3">
                            {procedures.map((procedure) => (
                                <DocumentationCard
                                    key={procedure.id}
                                    procedure={procedure}
                                    onView={(filter) => setViewing({ procedure, comparing: false, filter })}
                                    onCompare={() => setViewing({ procedure, comparing: true, filter: 'all' })}
                                />
                            ))}
                        </div>
                    ) : (
                        <Empty
                            search={filters.search}
                            filtered={filters.filter !== 'all'}
                            onClearSearch={() => setSearch('')}
                            onClearFilter={() => setFilter('all')}
                        />
                    )}
                </div>

                {comparing ? (
                    <PhotoComparison
                        before={comparing[0]}
                        after={comparing[1]}
                        onGallery={() => setViewing((open) => open && { ...open, comparing: false })}
                        onClose={() => setViewing(null)}
                    />
                ) : (
                    viewing &&
                    viewing.procedure.photos.length > 0 && (
                        <PhotoGallery
                            key={`${viewing.procedure.id}-${viewing.filter}`}
                            photos={viewing.procedure.photos}
                            initialFilter={viewing.filter}
                            onClose={() => setViewing(null)}
                        />
                    )
                )}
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
                '/gallery',
                { busca: search || undefined, filtro: filter === 'all' ? undefined : filter },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);

        return () => window.clearTimeout(timeout);
    }, [search, filter]);
}

function DocumentationCard({
    procedure,
    onView,
    onCompare,
}: {
    procedure: ProcedureRow;
    onView: (filter: PhotoLabel | 'all') => void;
    onCompare: () => void;
}) {
    const photoCount = procedure.photos.length;
    const editHref = `/patients/${procedure.patientId}/procedures/${procedure.id}/edit`;

    return (
        <article
            data-photo-documentation={procedure.id}
            className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
        >
            <div className="flex flex-col gap-3 px-4 py-3.5 sm:flex-row sm:items-start sm:justify-between">
                <div className="flex min-w-0 gap-3">
                    <div className="flex size-10 shrink-0 items-center justify-center rounded-full border border-[#DBCAC5] bg-[#FAF5F5] text-sm font-semibold text-[#C18080]">
                        {procedure.patientInitial}
                    </div>

                    <div className="min-w-0">
                        <Link
                            href={`/patients/${procedure.patientId}`}
                            className="block truncate text-sm font-semibold text-charcoal transition-colors hover:text-[#C18080]"
                        >
                            {procedure.patientName}
                        </Link>
                        <div className="mt-1 flex flex-wrap items-center gap-1.5">
                            <span
                                className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${categoryTones[procedure.category]}`}
                            >
                                {procedure.categoryLabel}
                            </span>
                            <span className="text-xs text-zinc-400">{procedure.date}</span>
                        </div>
                        <h2 className="mt-1 truncate font-serif text-base font-semibold text-charcoal">
                            {procedure.title}
                        </h2>
                    </div>
                </div>

                <div className="flex shrink-0 items-center gap-2">
                    <span className={`rounded-full px-2.5 py-1 text-xs font-semibold ${statusTones[procedure.status]}`}>
                        {procedure.statusLabel}
                    </span>
                    <span className="rounded-full bg-zinc-50 px-2.5 py-1 text-xs font-medium text-zinc-500">
                        {procedure.filledSlots}/{procedure.requiredSlots}
                    </span>
                </div>
            </div>

            <div
                className={`grid grid-cols-2 gap-2 border-y border-zinc-100 bg-[#FAF5F5]/55 p-3 ${
                    procedure.slots.length === 3 ? 'sm:grid-cols-3' : 'sm:grid-cols-4'
                }`}
                data-tour="gallery-slots"
            >
                {procedure.slots.map((slot) =>
                    slot.photoUrl ? (
                        <button
                            key={slot.label}
                            type="button"
                            onClick={() => onView(slot.label)}
                            aria-label={`Ver fotos de ${slot.name}`}
                            className="group relative aspect-[4/3] overflow-hidden rounded-xl bg-zinc-100 text-left shadow-sm ring-1 ring-zinc-100 transition-transform active:scale-[0.99] sm:aspect-square"
                        >
                            <img
                                src={slot.photoUrl}
                                alt={slot.name}
                                loading="lazy"
                                className="size-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
                            />
                            <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/65 to-transparent px-2.5 pt-6 pb-2">
                                <div className="flex items-end justify-between gap-2">
                                    <span className="truncate text-[10px] font-bold tracking-wider text-white uppercase">
                                        {slot.name}
                                    </span>
                                    {slot.count > 1 && (
                                        <span className="shrink-0 rounded-full bg-white/90 px-1.5 py-0.5 text-[10px] font-bold text-charcoal">
                                            {slot.count}
                                        </span>
                                    )}
                                </div>
                            </div>
                        </button>
                    ) : (
                        <Link
                            key={slot.label}
                            href={editHref}
                            aria-label={`Adicionar foto de ${slot.name}`}
                            className="flex aspect-[4/3] flex-col items-center justify-center gap-1.5 rounded-xl border border-dashed border-[#DBCAC5] bg-[#FAF5F5] px-3 text-center transition-colors hover:bg-[#F3ECEC] sm:aspect-square"
                        >
                            <span className="flex size-9 items-center justify-center rounded-full bg-white text-[#C18080] shadow-sm ring-1 ring-[#DBCAC5]">
                                <Camera aria-hidden="true" className="size-4" />
                            </span>
                            <span className="text-xs font-semibold text-[#7A5E5B]">{slot.name}</span>
                            <span className="text-[10px] font-medium text-[#A08480]">
                                {slot.required ? 'Adicionar' : 'Opcional'}
                            </span>
                        </Link>
                    ),
                )}
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 px-4 py-3" data-tour="gallery-actions">
                <p className="text-xs text-zinc-400">
                    {photoCount} {photoCount === 1 ? 'foto registrada' : 'fotos registradas'}
                </p>

                <div className="flex items-center gap-2">
                    {photoCount > 0 && (
                        <button
                            type="button"
                            onClick={() => onView('all')}
                            className="inline-flex items-center gap-1.5 rounded-xl bg-zinc-50 px-3 py-1.5 text-xs font-medium text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-charcoal"
                        >
                            <Images aria-hidden="true" className="size-3.5" />
                            Ver fotos
                        </button>
                    )}

                    {comparisonPair(procedure.photos) ? (
                        <button
                            type="button"
                            onClick={onCompare}
                            className="inline-flex items-center gap-1.5 rounded-xl bg-[#C18080] px-3 py-1.5 text-xs font-semibold text-white shadow-sm transition-colors hover:bg-[#A96A6A]"
                        >
                            <ArrowLeftRight aria-hidden="true" className="size-3.5" />
                            Comparar
                        </button>
                    ) : (
                        <span className="inline-flex items-center gap-1.5 rounded-xl bg-[#FAF5F5] px-3 py-1.5 text-xs font-medium text-[#A08480] ring-1 ring-[#DBCAC5]">
                            <TriangleAlert aria-hidden="true" className="size-3.5" />
                            Comparação incompleta
                        </span>
                    )}
                </div>
            </div>
        </article>
    );
}

function Empty({
    search,
    filtered,
    onClearSearch,
    onClearFilter,
}: {
    search: string;
    filtered: boolean;
    onClearSearch: () => void;
    onClearFilter: () => void;
}) {
    if (search) {
        return (
            <EmptyState
                icon={Search}
                eyebrow="Busca sem resultado"
                title="Nenhuma foto neste recorte"
                description="Não encontramos pacientes ou procedimentos com esse termo. Limpe a busca para rever a documentação."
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
                icon={PhotoIcon}
                eyebrow="Filtro aplicado"
                title="Nenhuma documentação neste status"
                description="Volte à visão completa para acompanhar todos os registros fotográficos."
            >
                <button type="button" onClick={onClearFilter} className={emptyStateActionClasses}>
                    <LayoutGrid aria-hidden="true" className="size-4" />
                    Ver toda a galeria
                </button>
            </EmptyState>
        );
    }

    return (
        <EmptyState
            icon={PhotoIcon}
            eyebrow="Documentação fotográfica"
            title="Comece pelo primeiro procedimento"
            description="As fotos clínicas serão organizadas automaticamente por paciente, procedimento e etapa do atendimento."
        >
            <Link href="/patients" className={emptyStateActionClasses}>
                <Users aria-hidden="true" className="size-4" />
                Escolher paciente
            </Link>
        </EmptyState>
    );
}
