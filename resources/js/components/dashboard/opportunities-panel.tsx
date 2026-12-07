import { Link } from '@inertiajs/react';
import { ChevronRight, Plus } from 'lucide-react';

import { CalendarDaysIcon } from '@/components/icons';
import type { AppointmentFormTarget } from '@/components/scheduling/appointment-form';

export interface Opportunity {
    patientId: number;
    patientName: string;
    category: string;
    categoryLabel: string;
    expectedReturn: string;
    /** `set`. */
    month: string;
    /** `20 de setembro`. */
    dayLabel: string;
}

export interface Opportunities {
    count: number;
    items: Opportunity[];
}

const calendarUrl = '/agenda?view=next_30_days';

/** The dashboard's "Oportunidades": returns expected over the next 30 days, each ready to book. */
export function OpportunitiesPanel({
    opportunities,
    onBook,
}: {
    opportunities: Opportunities;
    onBook: (target: AppointmentFormTarget) => void;
}) {
    const { count, items } = opportunities;

    return (
        <section
            data-return-opportunities
            data-tour="dashboard-opportunities"
            className="w-full overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm sm:max-w-3xl"
        >
            <div className="flex items-center justify-between gap-3 border-b border-zinc-100 bg-gradient-to-r from-white to-rose-quartz px-4 py-3.5">
                <div className="flex min-w-0 items-center gap-3">
                    <span className="inline-flex size-9 shrink-0 items-center justify-center rounded-xl bg-rose-quartz text-[#A15F5F]">
                        <CalendarDaysIcon className="size-5" />
                    </span>
                    <div className="min-w-0">
                        <div className="flex items-center gap-2">
                            <h2 className="text-base font-semibold text-charcoal">Oportunidades</h2>
                            <span className="inline-flex min-w-5 items-center justify-center rounded-full bg-[#EFD6D6] px-1.5 py-0.5 text-[10px] font-bold text-[#8A4B4B]">
                                {count}
                            </span>
                        </div>
                        <p className="text-xs text-zinc-400">Retornos previstos nos próximos 30 dias</p>
                    </div>
                </div>

                <Link
                    href={calendarUrl}
                    className="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-[#A15F5F] transition-colors hover:text-[#7A4444]"
                >
                    Ver calendário
                    <ChevronRight className="size-4" />
                </Link>
            </div>

            {items.length === 0 ? (
                <div className="flex min-h-24 items-center justify-center px-4 py-6 text-center">
                    <p className="text-sm font-medium text-zinc-400">Nenhum retorno previsto para este período.</p>
                </div>
            ) : (
                <>
                    <div className="grid grid-cols-1 gap-px bg-zinc-100 sm:grid-cols-2">
                        {items.map((opportunity, index) => (
                            <div
                                key={`${opportunity.patientId}-${opportunity.category}-${opportunity.expectedReturn}-${index}`}
                                data-return-opportunity={index}
                                className="flex min-w-0 items-center gap-3 bg-white p-4"
                            >
                                <Link
                                    href={`/patients/${opportunity.patientId}`}
                                    className="flex min-w-0 flex-1 items-center gap-3 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-deep-rose"
                                >
                                    <span className="flex size-12 shrink-0 flex-col items-center justify-center rounded-xl bg-rose-quartz text-[#8A4B4B]">
                                        <span className="text-[9px] leading-none font-bold tracking-wide uppercase">
                                            {opportunity.month}
                                        </span>
                                        <span className="mt-0.5 font-serif text-xl leading-none font-semibold">
                                            {opportunity.expectedReturn.slice(8, 10)}
                                        </span>
                                    </span>
                                    <span className="min-w-0">
                                        <span className="block truncate text-sm font-semibold text-charcoal">
                                            {opportunity.patientName}
                                        </span>
                                        <span className="mt-0.5 block truncate text-xs text-zinc-400">
                                            {opportunity.categoryLabel}
                                        </span>
                                    </span>
                                </Link>

                                <button
                                    type="button"
                                    onClick={() =>
                                        onBook({
                                            patient: { id: opportunity.patientId, name: opportunity.patientName },
                                            category: opportunity.category,
                                            visitType: 'retorno',
                                            scheduledOn: opportunity.expectedReturn,
                                        })
                                    }
                                    aria-label={`Agendar retorno de ${opportunity.patientName} para ${opportunity.dayLabel}`}
                                    className="inline-flex size-10 shrink-0 items-center justify-center rounded-xl border border-[#EFD6D6] bg-rose-quartz text-[#A15F5F] transition-all hover:bg-[#F4E1E1] active:scale-95"
                                >
                                    <Plus className="size-4" />
                                </button>
                            </div>
                        ))}
                    </div>

                    {count > items.length && (
                        <Link
                            href={calendarUrl}
                            className="flex w-full items-center justify-center gap-1 border-t border-zinc-100 px-4 py-3 text-xs font-semibold text-[#A15F5F] transition-colors hover:bg-rose-quartz"
                        >
                            Ver mais {count - items.length} no calendário
                            <ChevronRight className="size-4" />
                        </Link>
                    )}
                </>
            )}
        </section>
    );
}
