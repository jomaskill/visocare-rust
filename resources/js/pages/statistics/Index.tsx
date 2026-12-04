import { router } from '@inertiajs/react';

import { EmptyState } from '@/components/empty-state';
import { Field, Label, Select } from '@/components/form';
import { ChartBarIcon } from '@/components/icons';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

interface Tally {
    label: string;
    count: number;
    countLabel: string;
    value: string;
}

interface Props {
    year: number;
    onlyWithPrice: boolean;
    availableYears: number[];
    total: Tally;
    months: Tally[];
}

const card = 'rounded-2xl border border-[#DBCAC5]/60 bg-white p-4';

export default function Index({ year, onlyWithPrice, availableYears, total, months }: Props) {
    const filter = (ano: number, comValor: boolean) =>
        router.get(
            '/statistics',
            { ano, com_valor: comValor || undefined },
            { preserveState: true, preserveScroll: true, replace: true },
        );

    return (
        <AppLayout current="relatorios">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <div>
                    <h1 className="font-serif text-2xl font-semibold text-charcoal">Relatórios</h1>
                    <p className="mt-0.5 text-sm text-zinc-400">Procedimentos realizados por mês</p>
                </div>

                <div className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
                    <Field className="sm:w-40">
                        <Label htmlFor="year">Ano</Label>
                        <Select
                            id="year"
                            value={year}
                            onChange={(event) => filter(Number(event.target.value), onlyWithPrice)}
                        >
                            {availableYears.map((option) => (
                                <option key={option} value={option}>
                                    {option}
                                </option>
                            ))}
                        </Select>
                    </Field>

                    <label className="flex items-center gap-3">
                        <button
                            type="button"
                            role="switch"
                            aria-checked={onlyWithPrice}
                            onClick={() => filter(year, !onlyWithPrice)}
                            className={cn(
                                'relative inline-flex h-5 w-8 min-w-8 items-center rounded-full transition',
                                onlyWithPrice ? 'bg-[#C18080]' : 'bg-zinc-800/15',
                            )}
                        >
                            <span
                                className={cn(
                                    'size-3.5 rounded-full bg-white transition',
                                    onlyWithPrice ? 'translate-x-[0.9375rem]' : 'translate-x-[0.1875rem]',
                                )}
                            />
                        </button>
                        <span className="text-sm font-medium text-zinc-800">Somente com valor</span>
                    </label>
                </div>

                <div className="grid grid-cols-2 gap-3">
                    <div className={card}>
                        <p className="text-xs text-zinc-400">Procedimentos em {year}</p>
                        <p className="mt-1 text-2xl font-semibold text-charcoal tabular-nums">{total.count}</p>
                    </div>
                    <div className={card}>
                        <p className="text-xs text-zinc-400">Valor total</p>
                        <p className="mt-1 text-2xl font-semibold text-charcoal tabular-nums">{total.value}</p>
                    </div>
                </div>

                {total.count === 0 ? (
                    <EmptyState
                        icon={ChartBarIcon}
                        eyebrow="Relatórios"
                        title={
                            onlyWithPrice
                                ? `Nenhum procedimento com valor em ${year}`
                                : `Nenhum procedimento em ${year}`
                        }
                        description="Os procedimentos registrados com data neste ano aparecem aqui, mês a mês."
                    />
                ) : (
                    <ul className="divide-y divide-zinc-100 rounded-2xl border border-[#DBCAC5]/60 bg-white">
                        {months.map((month) => (
                            <li
                                key={month.label}
                                className="flex min-h-14 items-center justify-between gap-3 px-4 py-3"
                            >
                                <div>
                                    <p className="text-sm font-medium text-charcoal">{month.label}</p>
                                    <p className="text-xs text-zinc-400">{month.countLabel}</p>
                                </div>
                                <p
                                    className={cn(
                                        'text-sm font-semibold tabular-nums',
                                        month.count === 0 ? 'text-zinc-400' : 'text-charcoal',
                                    )}
                                >
                                    {month.value}
                                </p>
                            </li>
                        ))}
                    </ul>
                )}
            </div>
        </AppLayout>
    );
}
