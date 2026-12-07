import { Link, router } from '@inertiajs/react';
import {
    Archive,
    ArrowLeft,
    Banknote,
    ChevronDown,
    CircleX,
    ClipboardList,
    FileCheck,
    FileDown,
    FileText,
    Plus,
    Printer,
    SquarePen,
    Trash2,
    TriangleAlert,
    type LucideIcon,
} from 'lucide-react';
import type { ReactNode } from 'react';

import { SigningLinkShare } from '@/components/signing-link-share';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

type AgreementType =
    | 'image_authorization'
    | 'anamnese'
    | 'contrato_prestacao_servicos'
    | 'contrato_pagamento_antecipado'
    | 'desistencia_interrupcao';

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

interface Document {
    kind: AgreementType;
    title: string;
    href: string;
    signed: boolean;
    status: string;
    note: string;
    printUrl: string;
    fillHref: string | null;
    share: Share | null;
}

/** A pending document's share icons; never the link itself. */
interface Share {
    documentType: string;
    modelId: number;
    label: string;
    issuance: string | null;
}

interface ProcedureTerm {
    id: number;
    title: string;
    category: Category;
    categoryLabel: string;
    href: string;
    signed: boolean;
    status: string;
    note: string;
    printUrl: string;
    share: Share | null;
}

interface PrepaidContract {
    id: number;
    procedure: string;
    summary: string;
    signed: boolean;
    status: string;
    printUrl: string;
    share: Share | null;
}

interface SupersededVersion {
    id: number;
    title: string;
    note: string;
    printUrl: string;
}

interface Props {
    patient: { id: number; name: string; phone: string | null };
    canShareLinks: boolean;
    patientTerms: Document[];
    procedures: ProcedureTerm[];
    clinicContracts: Document[];
    prepaidContracts: {
        summary: string;
        newHref: string;
        blankPrintUrl: string;
        contracts: PrepaidContract[];
    };
    superseded: SupersededVersion[];
}

const documentIcons: Record<AgreementType, LucideIcon> = {
    anamnese: ClipboardList,
    image_authorization: FileText,
    contrato_prestacao_servicos: FileCheck,
    contrato_pagamento_antecipado: Banknote,
    desistencia_interrupcao: CircleX,
};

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

const rowClasses = 'flex items-center gap-3 px-4 py-3 sm:gap-4 sm:px-5 sm:py-4';
const rowLinkClasses = 'flex min-w-0 flex-1 items-center gap-3 transition-opacity hover:opacity-80 sm:gap-4';
const titleClasses = 'line-clamp-2 text-sm font-semibold break-words hyphens-auto text-charcoal';
/** Every row on the hub shares the patient, and so the phone and the cadastro. */
type Sharing = { patientId: number; phone: string | null; canShare: boolean };

const brandIconClasses =
    'flex size-8 shrink-0 items-center justify-center rounded-full border border-muted-beige bg-[#FAF5F5] sm:size-10';

/** The Livewire `patients.agreements` hub: every document the patient holds, one row each. */
export default function Agreements({
    patient,
    canShareLinks,
    patientTerms,
    procedures,
    clinicContracts,
    prepaidContracts,
    superseded,
}: Props) {
    const [contratoServicos, desistencia] = clinicContracts;
    const sharing: Sharing = { patientId: patient.id, phone: patient.phone, canShare: canShareLinks };

    function deletePrepaid(contract: PrepaidContract) {
        if (
            window.confirm(
                'Excluir este contrato? Ele ainda não foi assinado e o link de assinatura deixará de funcionar.',
            )
        ) {
            router.delete(`/patients/${patient.id}/agreements/${contract.id}`, { preserveScroll: true });
        }
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-6 pb-6">
                <div className="flex items-center gap-3">
                    <button
                        type="button"
                        onClick={() => window.history.back()}
                        aria-label="Voltar"
                        className="flex size-9 items-center justify-center rounded-xl border border-zinc-100 bg-white text-zinc-400 shadow-sm transition-colors hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </button>
                    <div className="flex-1">
                        <p className="text-xs text-zinc-400">{patient.name}</p>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Documentos</h1>
                    </div>
                    <Link
                        href={`/patients/${patient.id}/prontuario`}
                        className="flex items-center gap-2 rounded-xl bg-[#C18080] px-4 py-2 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95"
                    >
                        <FileDown aria-hidden="true" className="size-4" />
                        Prontuário
                    </Link>
                </div>

                {!canShareLinks && (
                    // Said once for the page: every row below would otherwise need it.
                    <div
                        role="note"
                        className="flex items-start gap-2 rounded-xl border border-amber-200 bg-amber-50 px-4 py-3"
                    >
                        <TriangleAlert aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-amber-600" />
                        <p className="text-xs text-amber-800">
                            Complete o CPF e a data de nascimento do paciente para poder enviar um link de assinatura.
                        </p>
                    </div>
                )}

                <Section title="Termos do Paciente">
                    {patientTerms.map((document) => (
                        <DocumentRow key={document.kind} document={document} sharing={sharing} />
                    ))}
                </Section>

                {procedures.length > 0 && (
                    <Section title="Termos de Procedimentos">
                        {procedures.map((procedure) => (
                            <div key={procedure.id} className={rowClasses}>
                                <Link href={procedure.href} className={rowLinkClasses}>
                                    <div className="flex size-8 shrink-0 items-center justify-center rounded-full border border-zinc-100 bg-zinc-50 sm:size-10">
                                        <FileCheck aria-hidden="true" className="size-4 text-zinc-400" />
                                    </div>
                                    <div className="min-w-0 flex-1">
                                        <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5">
                                            <p className={titleClasses}>{procedure.title}</p>
                                            <span
                                                className={cn(
                                                    'shrink-0 rounded-full px-1.5 py-0.5 text-[10px] font-medium',
                                                    categoryTones[procedure.category],
                                                )}
                                            >
                                                {procedure.categoryLabel}
                                            </span>
                                        </div>
                                        <p className="mt-0.5 line-clamp-2 text-xs text-zinc-400">{procedure.note}</p>
                                    </div>
                                </Link>
                                <RowActions
                                    signed={procedure.signed}
                                    status={procedure.status}
                                    printUrl={procedure.printUrl}
                                    share={procedure.share}
                                    sharing={sharing}
                                />
                            </div>
                        ))}
                    </Section>
                )}

                <Section title="Contratos da Clínica">
                    {contratoServicos && <DocumentRow document={contratoServicos} sharing={sharing} />}

                    <div className="px-4 py-3 sm:px-5 sm:py-4">
                        <div className="flex items-center gap-3 sm:gap-4">
                            <div className={brandIconClasses}>
                                <Banknote aria-hidden="true" className="size-4 text-[#C18080]" />
                            </div>
                            <div className="min-w-0 flex-1">
                                <p className="text-sm font-semibold text-charcoal">
                                    Contratos com Pagamento Antecipado
                                </p>
                                <p className="mt-0.5 text-xs text-zinc-400">{prepaidContracts.summary}</p>
                            </div>
                            <div className="flex shrink-0 items-center gap-2">
                                <a
                                    href={prepaidContracts.blankPrintUrl}
                                    target="_blank"
                                    rel="noopener"
                                    title="Imprimir contrato em branco"
                                    aria-label="Imprimir contrato em branco"
                                    className="flex size-8 items-center justify-center rounded-lg text-zinc-300 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080]"
                                >
                                    <Printer aria-hidden="true" className="size-4" />
                                </a>
                                <Link
                                    href={prepaidContracts.newHref}
                                    className="flex items-center gap-1 rounded-lg bg-[#C18080] px-3 py-1.5 text-xs font-medium text-white transition-colors hover:bg-[#a06060]"
                                >
                                    <Plus aria-hidden="true" className="size-3.5" />
                                    Novo
                                </Link>
                            </div>
                        </div>

                        {prepaidContracts.contracts.length > 0 && (
                            <div className="mt-3 space-y-2 sm:ml-14">
                                {prepaidContracts.contracts.map((contract) => (
                                    <div
                                        key={contract.id}
                                        className="flex items-center gap-2 rounded-xl border border-zinc-100 bg-zinc-50 px-3 py-2"
                                    >
                                        <div className="min-w-0 flex-1">
                                            <p className="line-clamp-2 text-xs font-medium break-words hyphens-auto text-charcoal">
                                                {contract.procedure}
                                            </p>
                                            <p className="line-clamp-2 text-[10px] text-zinc-400">{contract.summary}</p>
                                        </div>
                                        <RowActions
                                            signed={contract.signed}
                                            status={contract.status}
                                            printUrl={contract.printUrl}
                                            printTitle="Imprimir este contrato"
                                            share={contract.share}
                                            sharing={sharing}
                                        >
                                            {!contract.signed && (
                                                <button
                                                    type="button"
                                                    onClick={() => deletePrepaid(contract)}
                                                    aria-label="Excluir contrato"
                                                    title="Excluir contrato"
                                                    className="inline-flex size-8 cursor-pointer items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-white hover:text-red-500"
                                                >
                                                    <Trash2 aria-hidden="true" className="size-4" />
                                                </button>
                                            )}
                                        </RowActions>
                                    </div>
                                ))}
                            </div>
                        )}
                    </div>

                    {desistencia && <DocumentRow document={desistencia} sharing={sharing} />}
                </Section>

                {superseded.length > 0 && (
                    <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                        <details className="group">
                            <summary className="flex cursor-pointer list-none items-center gap-3 px-5 py-4">
                                <Archive aria-hidden="true" className="size-4 text-zinc-300" />
                                <span className="text-sm font-medium text-zinc-500">
                                    Vias anteriores ({superseded.length})
                                </span>
                                <ChevronDown
                                    aria-hidden="true"
                                    className="ml-auto size-4 text-zinc-300 transition-transform group-open:rotate-180"
                                />
                            </summary>

                            <div className="divide-y divide-zinc-50 border-t border-zinc-50">
                                {superseded.map((previous) => (
                                    <div key={previous.id} className="flex items-center gap-3 px-5 py-3">
                                        <div className="min-w-0 flex-1">
                                            <p className="text-sm text-zinc-600">{previous.title}</p>
                                            <p className="mt-0.5 text-xs text-zinc-400">{previous.note}</p>
                                        </div>
                                        <a
                                            href={previous.printUrl}
                                            target="_blank"
                                            rel="noopener"
                                            title="Imprimir esta via"
                                            aria-label="Imprimir esta via"
                                            className="flex size-8 shrink-0 items-center justify-center rounded-lg text-zinc-300 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080]"
                                        >
                                            <Printer aria-hidden="true" className="size-4" />
                                        </a>
                                    </div>
                                ))}
                            </div>
                        </details>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
            <div className="border-b border-zinc-50 px-5 py-4">
                <h2 className="font-serif text-base font-semibold text-charcoal">{title}</h2>
            </div>
            <div className="divide-y divide-zinc-50">{children}</div>
        </div>
    );
}

function DocumentRow({ document, sharing }: { document: Document; sharing: Sharing }) {
    const Icon = documentIcons[document.kind];

    return (
        <div className={rowClasses}>
            <Link href={document.href} className={rowLinkClasses}>
                <div className={brandIconClasses}>
                    <Icon aria-hidden="true" className="size-4 text-[#C18080]" />
                </div>
                <div className="min-w-0 flex-1">
                    <p className={titleClasses}>{document.title}</p>
                    <p
                        className={cn(
                            'mt-0.5 line-clamp-2 text-xs',
                            document.signed ? 'text-green-600' : 'text-zinc-400',
                        )}
                    >
                        {document.note}
                    </p>
                </div>
            </Link>
            <RowActions
                signed={document.signed}
                status={document.status}
                printUrl={document.printUrl}
                fillHref={document.fillHref}
                share={document.share}
                sharing={sharing}
            />
        </div>
    );
}

/**
 * The right-hand cluster of a row: [leading] [fill | copy, WhatsApp] [print]
 * [status]. A pending document offers copy and WhatsApp before any link
 * exists; the first tap issues or reuses the link and sends it.
 */
function RowActions({
    signed,
    status,
    printUrl,
    printTitle = 'Imprimir documento',
    fillHref = null,
    share = null,
    sharing,
    children,
}: {
    signed: boolean;
    status: string;
    printUrl: string;
    printTitle?: string;
    fillHref?: string | null;
    share?: Share | null;
    sharing: Sharing;
    children?: ReactNode;
}) {
    return (
        <div className="flex shrink-0 flex-nowrap items-center gap-0.5 sm:gap-1.5">
            {children}

            {!signed && fillHref && (
                <Link
                    href={fillHref}
                    aria-label="Preencher para gerar o link"
                    title="Preencher para gerar o link"
                    className="inline-flex size-8 items-center justify-center rounded-lg text-[#C18080] transition-colors hover:bg-[#FAF5F5]"
                >
                    <SquarePen aria-hidden="true" className="size-4" />
                </Link>
            )}

            {!signed && !fillHref && share && (
                <SigningLinkShare
                    patientId={sharing.patientId}
                    documentType={share.documentType}
                    modelId={share.modelId}
                    label={share.label}
                    issuance={share.issuance}
                    canShare={sharing.canShare}
                    patientPhone={sharing.phone}
                />
            )}

            <a
                href={printUrl}
                target="_blank"
                rel="noopener"
                aria-label={printTitle}
                title={printTitle}
                className="inline-flex size-8 items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080]"
            >
                <Printer aria-hidden="true" className="size-4" />
            </a>

            <span
                className={cn(
                    'min-w-[3.75rem] rounded-full border px-1.5 py-0.5 text-center text-[10px] font-medium whitespace-nowrap',
                    signed
                        ? 'border-emerald-200 bg-emerald-50 text-emerald-700'
                        : 'border-amber-200 bg-amber-50 text-amber-700',
                )}
            >
                {status}
            </span>
        </div>
    );
}
