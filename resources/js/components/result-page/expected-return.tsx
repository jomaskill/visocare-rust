import { useForm } from '@inertiajs/react';
import { CalendarCheck, CalendarDays } from 'lucide-react';
import { useState } from 'react';

import { Field, FieldError, Label, Optional, Select, Textarea } from '@/components/form';
import { cn } from '@/lib/utils';

export interface ExpectedReturn {
    category: string;
    name: string;
    date: string;
    due: boolean;
    /** `4 de agosto de 2026 às 14:30`, once the visit is on the agenda. */
    bookedFor: string | null;
    requested: boolean;
}

const days = [
    { value: 'seg', label: 'Seg' },
    { value: 'ter', label: 'Ter' },
    { value: 'qua', label: 'Qua' },
    { value: 'qui', label: 'Qui' },
    { value: 'sex', label: 'Sex' },
    { value: 'sab', label: 'Sáb' },
];

const periods = [
    { value: 'qualquer', label: 'Qualquer horário' },
    { value: 'manha', label: 'Manhã' },
    { value: 'tarde', label: 'Tarde' },
    { value: 'noite', label: 'Noite' },
];

/** When a return is expected and, unless it is already booked or asked for, the way to ask for it. */
export function ExpectedReturnItem({ token, expected }: { token: string; expected: ExpectedReturn }) {
    const [asking, setAsking] = useState(false);
    const Icon = expected.bookedFor ? CalendarCheck : CalendarDays;
    const canAsk = !expected.bookedFor && !expected.requested;

    return (
        <li className="space-y-4 py-4">
            <div className="flex items-start gap-3">
                <Icon aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-[#C18080]" />
                <div className="min-w-0 flex-1">
                    <p className="text-sm font-medium text-zinc-800">{expected.name}</p>
                    {expected.bookedFor ? (
                        <p className="text-sm text-zinc-600">Agendado para {expected.bookedFor}</p>
                    ) : (
                        <p className="text-sm text-zinc-500">
                            {expected.date}
                            {expected.due && ' · já pode voltar'}
                        </p>
                    )}
                    {expected.requested && !expected.bookedFor && (
                        <p role="status" className="mt-1 text-sm text-[#a06060]">
                            Pedido enviado. Aguarde o contato para combinar o horário.
                        </p>
                    )}
                </div>
            </div>

            {canAsk && !asking && (
                <button
                    type="button"
                    onClick={() => setAsking(true)}
                    className="min-h-11 w-full rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all active:scale-95"
                >
                    Quero voltar
                </button>
            )}

            {canAsk && asking && (
                <ReturnRequestForm token={token} category={expected.category} onCancel={() => setAsking(false)} />
            )}
        </li>
    );
}

function ReturnRequestForm({ token, category, onCancel }: { token: string; category: string; onCancel: () => void }) {
    const { data, setData, post, processing, errors } = useForm({
        category,
        preferred_days: [] as string[],
        preferred_period: 'qualquer',
        note: '',
    });

    function toggle(day: string) {
        setData(
            'preferred_days',
            data.preferred_days.includes(day)
                ? data.preferred_days.filter((chosen) => chosen !== day)
                : [...data.preferred_days, day],
        );
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post(`/meu-resultado/${token}/retornos`, { preserveScroll: true, onSuccess: onCancel });
    }

    return (
        <form onSubmit={submit} noValidate className="space-y-4">
            <fieldset className="space-y-2">
                <legend className="text-sm font-medium text-zinc-800">Quais dias são melhores?</legend>
                <div className="flex flex-wrap gap-2">
                    {days.map((day) => {
                        const chosen = data.preferred_days.includes(day.value);

                        return (
                            <button
                                key={day.value}
                                type="button"
                                aria-pressed={chosen}
                                onClick={() => toggle(day.value)}
                                className={cn(
                                    'min-h-11 min-w-12 rounded-xl border px-3 text-sm font-medium transition-colors',
                                    chosen
                                        ? 'border-[#C18080] bg-[#C18080] text-white'
                                        : 'border-zinc-200 bg-white text-zinc-600',
                                )}
                            >
                                {day.label}
                            </button>
                        );
                    })}
                </div>
                <p className="text-xs text-zinc-500">Sem escolher nenhum, vale qualquer dia.</p>
                <FieldError>{errors.preferred_days}</FieldError>
            </fieldset>

            <Field>
                <Label htmlFor={`period-${category}`}>Período</Label>
                <Select
                    id={`period-${category}`}
                    value={data.preferred_period}
                    onChange={(event) => setData('preferred_period', event.target.value)}
                    invalid={!!errors.preferred_period}
                >
                    {periods.map((period) => (
                        <option key={period.value} value={period.value}>
                            {period.label}
                        </option>
                    ))}
                </Select>
                <FieldError>{errors.preferred_period}</FieldError>
            </Field>

            <Field>
                <Label htmlFor={`note-${category}`}>
                    Recado <Optional />
                </Label>
                <Textarea
                    id={`note-${category}`}
                    value={data.note}
                    onChange={(event) => setData('note', event.target.value)}
                    rows={3}
                    maxLength={500}
                    invalid={!!errors.note}
                />
                <FieldError>{errors.note}</FieldError>
            </Field>

            <FieldError>{errors.category}</FieldError>
            <p className="text-xs text-zinc-500">Isto é um pedido. O horário será combinado com você.</p>

            <div className="flex gap-2">
                <button
                    type="submit"
                    disabled={processing}
                    className="min-h-11 flex-1 rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                >
                    Enviar pedido
                </button>
                <button
                    type="button"
                    onClick={onCancel}
                    className="min-h-11 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600"
                >
                    Cancelar
                </button>
            </div>
        </form>
    );
}
