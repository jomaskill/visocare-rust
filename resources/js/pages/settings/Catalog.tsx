import { Link, router, useForm } from '@inertiajs/react';
import { ArrowLeft, ClipboardList, Pencil, Trash2, Undo2 } from 'lucide-react';
import { useState } from 'react';

import { Badge } from '@/components/badge';
import { Field, FieldError, Input, Label, PrimaryButton, Select } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import AppLayout from '@/layouts/app';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

interface CatalogItem {
    id: number;
    name: string;
    unit: string;
    price: string;
    priceInput: string;
}

type IntervalUnit = 'months' | 'weeks';

interface IntervalField {
    category: string;
    label: string;
    off: boolean;
    amount: string;
    unit: IntervalUnit;
    defaultAmount: number | null;
}

interface IntervalDraft {
    off: boolean;
    amount: string;
    unit: IntervalUnit;
}

const maxAmount: Record<IntervalUnit, number> = { months: 36, weeks: 52 };

/** The Livewire `settings/service-catalog` page: the services and prices orçamentos start from, and when patients are due back. */
export default function Catalog({ items, intervals }: { items: CatalogItem[]; intervals: IntervalField[] }) {
    const [editingId, setEditingId] = useState<number | null>(null);
    const { data, setData, post, processing, errors, reset } = useForm({ name: '', unit: 'unidade', price: '' });

    function add() {
        post('/settings/catalog', { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <div className="flex items-center gap-3">
                    <Link
                        href="/settings"
                        aria-label="Voltar para as configurações"
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </Link>
                    <div>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Catálogo de Serviços</h1>
                        <p className="text-xs text-zinc-400">
                            Gerencie os serviços e preços dos orçamentos visuais e os intervalos de retorno
                        </p>
                    </div>
                </div>

                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        add();
                    }}
                    className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
                >
                    <p className="text-sm font-medium text-charcoal">Adicionar serviço</p>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                        <Field>
                            <Label htmlFor="new-name">Nome do serviço</Label>
                            <Input
                                id="new-name"
                                value={data.name}
                                onChange={(event) => setData('name', event.target.value)}
                                placeholder="Ex.: Botox, Preenchimento Labial"
                                invalid={Boolean(errors.name)}
                            />
                            <FieldError>{errors.name}</FieldError>
                        </Field>
                        <Field>
                            <Label htmlFor="new-unit">Unidade</Label>
                            <Input
                                id="new-unit"
                                value={data.unit}
                                onChange={(event) => setData('unit', event.target.value)}
                                placeholder="ex: ml, unidade, sessão"
                                invalid={Boolean(errors.unit)}
                            />
                            <FieldError>{errors.unit}</FieldError>
                        </Field>
                        <Field>
                            <Label htmlFor="new-price">Preço padrão (R$)</Label>
                            <Input
                                id="new-price"
                                value={data.price}
                                onChange={(event) => setData('price', formatMoney(event.target.value))}
                                placeholder="0,00"
                                inputMode="numeric"
                                invalid={Boolean(errors.price)}
                            />
                            <FieldError>{errors.price}</FieldError>
                        </Field>
                    </div>
                    <PrimaryButton type="submit" disabled={processing} className="px-4 py-2">
                        Adicionar serviço
                    </PrimaryButton>
                </form>

                <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                    {items.length === 0 ? (
                        <div className="py-10 text-center">
                            <ClipboardList aria-hidden="true" className="mx-auto mb-3 size-8 text-zinc-200" />
                            <p className="text-sm text-zinc-400">Nenhum serviço cadastrado.</p>
                            <p className="mt-1 text-xs text-zinc-300">
                                Adicione acima para usar nos orçamentos visuais.
                            </p>
                        </div>
                    ) : (
                        <ul className="divide-y divide-zinc-100">
                            {items.map((item) =>
                                editingId === item.id ? (
                                    <EditRow key={item.id} item={item} onDone={() => setEditingId(null)} />
                                ) : (
                                    <ItemRow key={item.id} item={item} onEdit={() => setEditingId(item.id)} />
                                ),
                            )}
                        </ul>
                    )}
                </div>

                <ReturnIntervals fields={intervals} />
            </div>
        </AppLayout>
    );
}

function draftOf(fields: IntervalField[]): Record<string, IntervalDraft> {
    return Object.fromEntries(
        fields.map((field) => [field.category, { off: field.off, amount: field.amount, unit: field.unit }]),
    );
}

/** Mirrors `ReturnIntervalSetting::is_default`: the category's lifespan in months, or off when it has none. */
function isDefault(field: IntervalField, draft: IntervalDraft): boolean {
    if (field.defaultAmount === null) {
        return draft.off;
    }

    return !draft.off && draft.unit === 'months' && Number(draft.amount) === field.defaultAmount;
}

function restoreLabel(defaultAmount: number | null): string {
    if (defaultAmount === null) {
        return 'Restaurar padrão (não acompanhar)';
    }

    return defaultAmount === 1 ? 'Restaurar padrão (1 mês)' : `Restaurar padrão (${defaultAmount} meses)`;
}

function ReturnIntervals({ fields }: { fields: IntervalField[] }) {
    const [impact, setImpact] = useState<string | null>(null);
    const form = useForm({ intervals: draftOf(fields), confirmed: false });
    const errors = form.errors as Record<string, string | undefined>;
    const hasErrors = Object.keys(errors).some((key) => key.startsWith('intervals.'));

    function change(category: string, values: Partial<IntervalDraft>) {
        form.setData('intervals', {
            ...form.data.intervals,
            [category]: { ...form.data.intervals[category], ...values },
        });
    }

    function restore(field: IntervalField) {
        change(field.category, {
            off: field.defaultAmount === null,
            amount: field.defaultAmount === null ? '' : String(field.defaultAmount),
            unit: 'months',
        });
    }

    function save(confirmed: boolean) {
        form.transform((data) => ({ ...data, confirmed }));
        form.put('/settings/return-intervals', {
            preserveScroll: true,
            onSuccess: (page) => {
                const summary = page.flash.intervalImpact;
                setImpact(typeof summary === 'string' ? summary : null);
            },
        });
    }

    return (
        <section
            id="intervalos-de-retorno"
            className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
        >
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    save(false);
                }}
            >
                <div className="p-4 sm:p-5">
                    <h2 className="font-serif text-base font-semibold text-charcoal">Intervalos de retorno</h2>
                    <p className="mt-1 text-xs text-zinc-400">
                        Tempo até o retorno esperado de cada categoria, usado no painel, na lista de pacientes e em
                        novos procedimentos. Ao salvar, vale também para procedimentos já registrados.
                    </p>
                </div>
                <ul className="divide-y divide-zinc-100 border-t border-zinc-100">
                    {fields.map((field) => {
                        const draft = form.data.intervals[field.category];
                        const customized = !isDefault(field, draft);
                        const error = errors[`intervals.${field.category}.amount`];

                        return (
                            <li
                                key={field.category}
                                data-interval={field.category}
                                className="space-y-2 px-4 py-3 sm:px-5"
                            >
                                <div className="flex items-start justify-between gap-3">
                                    <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-2 gap-y-1">
                                        <p className="text-sm font-semibold text-zinc-800">{field.label}</p>
                                        {customized && <Badge color="zinc">personalizado</Badge>}
                                    </div>
                                    <div className="flex shrink-0 items-center gap-2">
                                        <span className="text-sm font-medium text-zinc-800">Não acompanhar</span>
                                        <button
                                            type="button"
                                            role="switch"
                                            aria-checked={draft.off}
                                            aria-label={`Não acompanhar ${field.label}`}
                                            onClick={() => change(field.category, { off: !draft.off })}
                                            className={cn(
                                                'relative inline-flex h-5 w-8 min-w-8 items-center rounded-full transition',
                                                draft.off ? 'bg-[#C18080]' : 'bg-zinc-800/15',
                                            )}
                                        >
                                            <span
                                                className={cn(
                                                    'size-3.5 rounded-full bg-white transition',
                                                    draft.off ? 'translate-x-[0.9375rem]' : 'translate-x-[0.1875rem]',
                                                )}
                                            />
                                        </button>
                                    </div>
                                </div>
                                <div className="flex flex-wrap items-center gap-2">
                                    <Input
                                        type="number"
                                        inputMode="numeric"
                                        min={1}
                                        step={1}
                                        max={maxAmount[draft.unit]}
                                        value={draft.amount}
                                        onChange={(event) => change(field.category, { amount: event.target.value })}
                                        aria-label={`Intervalo de retorno de ${field.label}`}
                                        disabled={draft.off}
                                        placeholder={draft.off ? '—' : ''}
                                        invalid={Boolean(error)}
                                        className="w-20 disabled:opacity-75"
                                    />
                                    <div className="w-32">
                                        <Select
                                            value={draft.unit}
                                            onChange={(event) =>
                                                change(field.category, { unit: event.target.value as IntervalUnit })
                                            }
                                            aria-label={`Unidade do intervalo de ${field.label}`}
                                            disabled={draft.off}
                                            className="disabled:opacity-75"
                                        >
                                            <option value="months">meses</option>
                                            <option value="weeks">semanas</option>
                                        </Select>
                                    </div>
                                    {customized && (
                                        <button
                                            type="button"
                                            onClick={() => restore(field)}
                                            className="inline-flex basis-full items-center gap-2 rounded-lg px-3 py-1.5 text-sm font-medium text-zinc-800 hover:bg-zinc-800/5 sm:ms-auto sm:basis-auto"
                                        >
                                            <Undo2 aria-hidden="true" className="size-4 text-zinc-400" />
                                            {restoreLabel(field.defaultAmount)}
                                        </button>
                                    )}
                                </div>
                                <FieldError>{error}</FieldError>
                            </li>
                        );
                    })}
                </ul>
                <div className="space-y-3 border-t border-zinc-100 p-4 sm:p-5">
                    {hasErrors && (
                        <p className="text-sm text-red-600">Revise os intervalos destacados antes de salvar.</p>
                    )}
                    <PrimaryButton type="submit" disabled={form.processing} className="px-4 py-2">
                        Salvar
                    </PrimaryButton>
                </div>
            </form>

            <Dialog open={impact !== null} onOpenChange={(open) => !open && setImpact(null)}>
                <DialogContent className="w-[calc(100%-1rem)] max-w-md rounded-2xl p-3 sm:w-full sm:p-6">
                    <div className="space-y-4">
                        <div className="space-y-2">
                            <DialogTitle className="text-lg font-semibold text-zinc-800">
                                Salvar novos intervalos?
                            </DialogTitle>
                            <DialogDescription className="text-sm text-zinc-500">{impact}</DialogDescription>
                            <p className="text-sm text-zinc-500">
                                O acompanhamento e o histórico de contato desses pacientes não mudam.
                            </p>
                        </div>
                        <div className="flex justify-end gap-2">
                            <button
                                type="button"
                                onClick={() => setImpact(null)}
                                className="rounded-xl px-4 py-2 text-sm font-medium text-zinc-500 hover:bg-zinc-100"
                            >
                                Cancelar
                            </button>
                            <PrimaryButton disabled={form.processing} onClick={() => save(true)} className="px-4 py-2">
                                Salvar intervalos
                            </PrimaryButton>
                        </div>
                    </div>
                </DialogContent>
            </Dialog>
        </section>
    );
}

function ItemRow({ item, onEdit }: { item: CatalogItem; onEdit: () => void }) {
    function remove() {
        if (window.confirm(`Remover '${item.name}'?`)) {
            router.delete(`/settings/catalog/${item.id}`, { preserveScroll: true });
        }
    }

    return (
        <li data-catalog-item={item.id} className="flex items-center gap-3 px-5 py-3">
            <div className="min-w-0 flex-1">
                <p className="text-sm font-medium text-zinc-800">{item.name}</p>
                <p className="text-xs text-zinc-400">por {item.unit}</p>
            </div>
            <span className="shrink-0 text-sm font-semibold text-[#C18080]">{item.price}</span>
            <div className="flex shrink-0 items-center gap-1">
                <button
                    type="button"
                    onClick={onEdit}
                    aria-label={`Editar ${item.name}`}
                    className="flex size-7 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                >
                    <Pencil aria-hidden="true" className="size-3.5" />
                </button>
                <button
                    type="button"
                    onClick={remove}
                    aria-label={`Remover ${item.name}`}
                    className="flex size-7 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-red-50 hover:text-red-500"
                >
                    <Trash2 aria-hidden="true" className="size-3.5" />
                </button>
            </div>
        </li>
    );
}

function EditRow({ item, onDone }: { item: CatalogItem; onDone: () => void }) {
    const { data, setData, put, processing, errors } = useForm({
        name: item.name,
        unit: item.unit,
        price: item.priceInput,
    });

    function save() {
        put(`/settings/catalog/${item.id}`, { preserveScroll: true, onSuccess: onDone });
    }

    const error = errors.name ?? errors.unit ?? errors.price;

    return (
        <li data-catalog-item={item.id} className="space-y-2 px-5 py-3">
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    save();
                }}
                className="flex items-center gap-3"
            >
                <div className="grid flex-1 grid-cols-3 gap-2">
                    <Input
                        aria-label="Nome do serviço"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        invalid={Boolean(errors.name)}
                        className="h-8 text-sm"
                    />
                    <Input
                        aria-label="Unidade"
                        value={data.unit}
                        onChange={(event) => setData('unit', event.target.value)}
                        invalid={Boolean(errors.unit)}
                        className="h-8 text-sm"
                    />
                    <Input
                        aria-label="Preço padrão (R$)"
                        value={data.price}
                        onChange={(event) => setData('price', formatMoney(event.target.value))}
                        placeholder="0,00"
                        inputMode="numeric"
                        invalid={Boolean(errors.price)}
                        className="h-8 text-sm"
                    />
                </div>
                <div className="flex shrink-0 items-center gap-1">
                    <PrimaryButton type="submit" disabled={processing} className="px-3 py-1.5 text-xs">
                        Salvar
                    </PrimaryButton>
                    <button
                        type="button"
                        onClick={onDone}
                        className="rounded-xl px-3 py-1.5 text-xs font-medium text-zinc-500 hover:bg-zinc-100"
                    >
                        Cancelar
                    </button>
                </div>
            </form>
            <FieldError>{error}</FieldError>
        </li>
    );
}
