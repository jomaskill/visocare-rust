import { Link } from '@inertiajs/react';
import { CircleCheck, ChevronLeft, ExternalLink, FileText, SquarePen } from 'lucide-react';
import type { ReactNode } from 'react';

import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

import './agreement-preview.css';

/**
 * The frame every agreement page shares: the way back (to the record, or to
 * the documents for the contracts) and the header naming the document and
 * the patient.
 */
export function AgreementPage({
    patient,
    title,
    back,
    children,
}: {
    patient: { id: number; name: string };
    title: string;
    back?: { href: string; label: string };
    children: ReactNode;
}) {
    const { href, label } = back ?? { href: `/patients/${patient.id}`, label: 'Voltar ao prontuário' };

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <Link
                    href={href}
                    className="flex items-center gap-2 text-sm text-zinc-400 transition-colors hover:text-[#C18080]"
                >
                    <ChevronLeft aria-hidden="true" className="size-4" />
                    {label}
                </Link>

                <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <div className="flex items-center gap-3">
                        <div className="flex size-10 items-center justify-center rounded-full border border-[#DBCAC5] bg-[#FAF5F5]">
                            <FileText aria-hidden="true" className="size-5 text-[#C18080]" />
                        </div>
                        <div>
                            <h1 className="font-serif text-base font-semibold text-[#2C2C2C]">{title}</h1>
                            <p className="text-xs text-zinc-400">{patient.name}</p>
                        </div>
                    </div>
                </div>

                {children}
            </div>
        </AppLayout>
    );
}

/**
 * A signed document: when it was signed, its PDF, and the deliberate way to
 * take a new via, which supersedes this one and leaves it on record.
 */
export function SignedNotice({
    heading = 'Termo assinado',
    signedAt,
    printUrl,
    onSignNewVersion,
}: {
    heading?: string;
    signedAt: string;
    printUrl: string;
    onSignNewVersion: () => void;
}) {
    return (
        <>
            <div className="flex items-center gap-3 rounded-2xl border border-green-100 bg-green-50 p-5">
                <CircleCheck aria-hidden="true" className="size-6 shrink-0 text-green-500" />
                <div>
                    <p className="text-sm font-medium text-green-800">{heading}</p>
                    <p className="mt-0.5 text-xs text-green-600">Assinado em {signedAt}</p>
                </div>
                <a
                    href={printUrl}
                    target="_blank"
                    rel="noreferrer"
                    className="ml-auto flex items-center gap-1 text-xs font-medium text-[#C18080] hover:underline"
                >
                    <ExternalLink aria-hidden="true" className="size-3.5" />
                    Ver PDF
                </a>
            </div>

            <div className="flex justify-end">
                <button
                    type="button"
                    onClick={onSignNewVersion}
                    className="flex cursor-pointer items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-[#C18080]"
                >
                    <SquarePen aria-hidden="true" className="size-3.5" />
                    Assinar nova via
                </button>
            </div>
        </>
    );
}

/**
 * The document as it will be printed, rendered on the server from the same
 * template as the signed PDF.
 */
export function AgreementPreview({ html, refreshing = false }: { html: string; refreshing?: boolean }) {
    return (
        <div
            className={cn('transition-opacity', refreshing && 'opacity-60')}
            dangerouslySetInnerHTML={{ __html: html }}
        />
    );
}
