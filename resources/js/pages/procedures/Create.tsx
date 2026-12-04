import { useForm } from '@inertiajs/react';
import { ArrowLeft, Check } from 'lucide-react';
import { Fragment, type ReactNode, useState } from 'react';

import { Description, Field, FieldError, Input, Label, Select, Textarea } from '@/components/form';
import AppLayout from '@/layouts/app';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

interface Choice {
    value: string;
    label: string;
}

interface Props {
    patient: { id: number; name: string };
    today: string;
    categories: Choice[];
    paymentMethods: Choice[];
}

/**
 * The Livewire wizard's steps that are ported so far. Photos, consent and
 * the return plan slot in before the summary as their pieces land.
 */
const steps = ['Detalhes', 'Resumo'] as const;

/** The Livewire `procedures.create` wizard. */
export default function Create({ patient, today, categories, paymentMethods }: Props) {
    const [step, setStep] = useState(1);
    const { data, setData, post, processing, errors } = useForm({
        title: '',
        category: 'toxina_botulinica',
        procedure_date: today,
        price: '',
        payment_method: '',
        paid: false,
        description: '',
    });

    const categoryLabel = categories.find((category) => category.value === data.category)?.label;

    function back() {
        if (step > 1) {
            setStep(step - 1);
        } else {
            window.history.back();
        }
    }

    function save() {
        post(`/patients/${patient.id}/procedures`, { onError: () => setStep(1) });
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-5 pb-6">
                <div className="flex items-center gap-3">
                    <button
                        type="button"
                        onClick={back}
                        aria-label="Voltar"
                        className="flex size-9 items-center justify-center rounded-xl border border-zinc-100 bg-white text-zinc-400 shadow-sm transition-colors hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </button>
                    <div>
                        <p className="text-xs text-zinc-400">{patient.name}</p>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Novo Procedimento</h1>
                    </div>
                </div>

                <ol className="flex items-center gap-2 px-1">
                    {steps.map((label, index) => {
                        const number = index + 1;
                        const reached = step >= number;
                        const last = number === steps.length;

                        return (
                            <Fragment key={label}>
                                <li className="flex shrink-0 items-center gap-1.5">
                                    <span
                                        className={cn(
                                            'flex size-6 items-center justify-center rounded-full text-xs font-bold',
                                            reached ? 'bg-[#C18080] text-white' : 'bg-zinc-100 text-zinc-400',
                                        )}
                                    >
                                        {step > number ? <Check aria-hidden="true" className="size-3.5" /> : number}
                                    </span>
                                    <span
                                        className={cn(
                                            'hidden text-xs font-medium sm:inline',
                                            step === number ? 'text-charcoal' : 'text-zinc-400',
                                        )}
                                    >
                                        {label}
                                    </span>
                                </li>
                                {!last && (
                                    <li
                                        aria-hidden="true"
                                        className={cn('h-px flex-1', step > number ? 'bg-[#C18080]' : 'bg-zinc-200')}
                                    />
                                )}
                            </Fragment>
                        );
                    })}
                </ol>

                {step === 1 && (
                    <form
                        noValidate
                        onSubmit={(event) => {
                            event.preventDefault();
                            setStep(2);
                        }}
                        className="space-y-5"
                    >
                        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <h2 className="font-serif text-base font-semibold text-charcoal">
                                Detalhes do Procedimento
                            </h2>

                            <Field>
                                <Label htmlFor="title">Título do procedimento</Label>
                                <Input
                                    id="title"
                                    value={data.title}
                                    onChange={(event) => setData('title', event.target.value)}
                                    placeholder="Opcional. Ex: Preenchimento labial com 1ml"
                                    invalid={!!errors.title}
                                    autoFocus
                                />
                                <Description>Se ficar em branco, usaremos o nome da categoria.</Description>
                                <FieldError>{errors.title}</FieldError>
                            </Field>

                            <Field>
                                <Label htmlFor="category">Categoria</Label>
                                <Select
                                    id="category"
                                    value={data.category}
                                    onChange={(event) => setData('category', event.target.value)}
                                    invalid={!!errors.category}
                                >
                                    {categories.map((category) => (
                                        <option key={category.value} value={category.value}>
                                            {category.label}
                                        </option>
                                    ))}
                                </Select>
                                <FieldError>{errors.category}</FieldError>
                            </Field>

                            <Field>
                                <Label htmlFor="procedure_date">Data do procedimento</Label>
                                <Input
                                    id="procedure_date"
                                    type="date"
                                    value={data.procedure_date}
                                    onChange={(event) => setData('procedure_date', event.target.value)}
                                    invalid={!!errors.procedure_date}
                                    required
                                />
                                <FieldError>{errors.procedure_date}</FieldError>
                            </Field>

                            <Field>
                                <Label htmlFor="price">Valor (R$)</Label>
                                <Input
                                    id="price"
                                    value={data.price}
                                    onChange={(event) => setData('price', formatMoney(event.target.value))}
                                    placeholder="0,00"
                                    inputMode="numeric"
                                    autoComplete="off"
                                    invalid={!!errors.price}
                                />
                                <FieldError>{errors.price}</FieldError>
                            </Field>

                            <Field>
                                <Label htmlFor="payment_method">Forma de pagamento</Label>
                                <Select
                                    id="payment_method"
                                    value={data.payment_method}
                                    onChange={(event) => setData('payment_method', event.target.value)}
                                    invalid={!!errors.payment_method}
                                >
                                    <option value="">Não informado</option>
                                    {paymentMethods.map((method) => (
                                        <option key={method.value} value={method.value}>
                                            {method.label}
                                        </option>
                                    ))}
                                </Select>
                                <FieldError>{errors.payment_method}</FieldError>
                            </Field>

                            <label className="flex items-center justify-between gap-3">
                                <span className="text-sm font-medium text-zinc-800">Pagamento recebido</span>
                                <button
                                    type="button"
                                    role="switch"
                                    aria-checked={data.paid}
                                    onClick={() => setData('paid', !data.paid)}
                                    className={cn(
                                        'relative inline-flex h-5 w-8 min-w-8 items-center rounded-full transition',
                                        data.paid ? 'bg-[#C18080]' : 'bg-zinc-800/15',
                                    )}
                                >
                                    <span
                                        className={cn(
                                            'size-3.5 rounded-full bg-white transition',
                                            data.paid ? 'translate-x-[0.9375rem]' : 'translate-x-[0.1875rem]',
                                        )}
                                    />
                                </button>
                            </label>

                            <Field>
                                <Label htmlFor="description">Descrição / Observações</Label>
                                <Textarea
                                    id="description"
                                    value={data.description}
                                    onChange={(event) => setData('description', event.target.value)}
                                    placeholder="Produtos utilizados, técnica, recomendações pós-procedimento..."
                                    rows={3}
                                    invalid={!!errors.description}
                                />
                                <FieldError>{errors.description}</FieldError>
                            </Field>
                        </div>

                        <button
                            type="submit"
                            className="w-full rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95"
                        >
                            Continuar
                        </button>
                    </form>
                )}

                {step === 2 && (
                    <>
                        <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">Resumo</p>
                            <dl className="space-y-2">
                                <SummaryRow term="Procedimento">{data.title.trim() || categoryLabel}</SummaryRow>
                                <SummaryRow term="Categoria">{categoryLabel ?? '—'}</SummaryRow>
                                <SummaryRow term="Data">{longDate(data.procedure_date)}</SummaryRow>
                                {data.price && <SummaryRow term="Valor">R$ {data.price}</SummaryRow>}
                            </dl>
                        </div>

                        <button
                            type="button"
                            onClick={save}
                            disabled={processing}
                            className="w-full rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95 disabled:opacity-60"
                        >
                            Registrar Procedimento
                        </button>
                    </>
                )}
            </div>
        </AppLayout>
    );
}

function SummaryRow({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex justify-between text-sm">
            <dt className="text-zinc-500">{term}</dt>
            <dd className="ml-4 truncate font-medium text-charcoal">{children}</dd>
        </div>
    );
}

/** `14 de abril de 2026`, read from the date input's `2026-04-14`. */
function longDate(value: string) {
    const [year, month, day] = value.split('-').map(Number);

    if (!year || !month || !day) {
        return '—';
    }

    return new Date(year, month - 1, day).toLocaleDateString('pt-BR', {
        day: '2-digit',
        month: 'long',
        year: 'numeric',
    });
}
