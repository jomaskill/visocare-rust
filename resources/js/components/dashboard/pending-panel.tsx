import { Link } from '@inertiajs/react';
import { Check, ChevronRight, RefreshCw } from 'lucide-react';
import type { ReactNode } from 'react';

import { CurrencyDollarIcon, DocumentTextIcon } from '@/components/icons';
import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';
import { cn } from '@/lib/utils';

import { AcceptedQuoteList, type AcceptedQuote } from './accepted-quote-list';
import { EvaluationRequestList, type EvaluationRequest } from './evaluation-request-list';
import { ReturnRequestList, type ReturnRequest } from './return-request-list';

export interface PendingCounts {
    overdueReturns: number;
    unsignedDocuments: number;
    openBudgets: number;
}

/** The dashboard's "Pendências" section: what still needs the professional's attention. */
export function PendingPanel({
    pending,
    returnRequests,
    acceptedQuotes,
    evaluationRequests,
    onBook,
}: {
    pending: PendingCounts;
    returnRequests: ReturnRequest[];
    acceptedQuotes: AcceptedQuote[];
    evaluationRequests: EvaluationRequest[];
    onBook: (target: AppointmentFormTarget) => void;
}) {
    const allClear =
        returnRequests.length + acceptedQuotes.length + evaluationRequests.length === 0 &&
        Object.values(pending).every((count) => count === 0);

    return (
        <section
            data-tour="dashboard-metrics"
            className="w-full overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm sm:max-w-3xl"
        >
            <div className="flex items-center justify-between gap-3 border-b border-zinc-100 bg-gradient-to-r from-white to-rose-quartz px-4 py-3.5">
                <h2 className="text-base font-semibold text-charcoal">Pendências</h2>
                {allClear && (
                    <span className="inline-flex items-center gap-1 rounded-full bg-emerald-50 px-2 py-1 text-[10px] font-semibold text-emerald-700">
                        <Check className="size-3" />
                        Tudo em dia
                    </span>
                )}
            </div>

            <AcceptedQuoteList quotes={acceptedQuotes} onBook={onBook} />
            <EvaluationRequestList requests={evaluationRequests} />
            <ReturnRequestList requests={returnRequests} onBook={onBook} />

            <div
                data-pending-grid
                className="grid grid-cols-1 divide-y divide-zinc-100 sm:grid-cols-3 sm:divide-x sm:divide-y-0"
            >
                <PendingMetric
                    href="/patients?filtro=overdue_return"
                    metric="overdue-returns"
                    count={pending.overdueReturns}
                    countClassName="text-red-500"
                    icon={<RefreshCw className="size-5" />}
                    iconClassName="bg-red-50 text-red-500"
                    title="Retornos em atraso"
                    description="Pacientes fora da janela prevista"
                />
                <PendingMetric
                    href="/documents"
                    metric="unsigned-documents"
                    count={pending.unsignedDocuments}
                    countClassName="text-amber-500"
                    icon={<DocumentTextIcon className="size-5" />}
                    iconClassName="bg-amber-50 text-amber-500"
                    title="Documentos não assinados"
                    description="Anamneses e autorizações pendentes"
                />
                <PendingMetric
                    href="/treatment-plans"
                    metric="open-budgets"
                    count={pending.openBudgets}
                    countClassName="text-deep-rose"
                    icon={<CurrencyDollarIcon className="size-5" />}
                    iconClassName="bg-rose-quartz text-[#A15F5F]"
                    title="Orçamentos em aberto"
                    description="Propostas aguardando conclusão"
                />
            </div>
        </section>
    );
}

interface PendingMetricProps {
    href: string;
    metric: string;
    count: number;
    /** The count's colour while something is pending; zero is always grey. */
    countClassName: string;
    icon: ReactNode;
    iconClassName: string;
    title: string;
    description: string;
}

function PendingMetric({
    href,
    metric,
    count,
    countClassName,
    icon,
    iconClassName,
    title,
    description,
}: PendingMetricProps) {
    return (
        <Link
            href={href}
            data-pending-metric={metric}
            className="group flex min-h-36 flex-col justify-between gap-4 p-4 transition-colors hover:bg-rose-quartz"
        >
            <div className="flex items-start justify-between gap-3">
                <span className={cn('inline-flex size-10 items-center justify-center rounded-xl', iconClassName)}>
                    {icon}
                </span>
                <span className="inline-flex items-center gap-1.5">
                    <span
                        className={cn(
                            'font-serif text-3xl leading-none font-semibold',
                            count > 0 ? countClassName : 'text-zinc-300',
                        )}
                    >
                        {count}
                    </span>
                    <ChevronRight className="size-4 text-zinc-300 transition-transform group-hover:translate-x-0.5" />
                </span>
            </div>
            <div>
                <p className="text-sm font-semibold text-charcoal">{title}</p>
                <p className="mt-1 text-xs leading-snug text-zinc-400">{description}</p>
            </div>
        </Link>
    );
}
