import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { FieldError } from '@/components/form';
import { noPreference, VisitPreferenceFields } from '@/components/visit-preference-fields';

interface PhaseChoice {
    phase: number;
    total: string;
    totalCents: number;
}

const money = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' });

/** The patient picks the phases they want, says when they can come and accepts. */
export function AcceptanceForm({ token, phases }: { token: string; phases: PhaseChoice[] }) {
    const [open, setOpen] = useState(false);
    const { data, setData, transform, post, processing, errors } = useForm({
        phases: phases.map((phase) => phase.phase),
        ...noPreference,
    });
    const total = phases
        .filter((phase) => data.phases.includes(phase.phase))
        .reduce((sum, phase) => sum + phase.totalCents, 0);

    function toggle(phase: number) {
        setData(
            'phases',
            data.phases.includes(phase) ? data.phases.filter((chosen) => chosen !== phase) : [...data.phases, phase],
        );
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        transform((fields) => ({ ...fields, seen_total: total }));
        post(`/orcamento/${token}/aceite`, { preserveScroll: true });
    }

    if (!open) {
        return (
            <button
                type="button"
                onClick={() => setOpen(true)}
                className="min-h-14 w-full rounded-2xl bg-[#C18080] text-sm font-semibold text-white shadow-sm transition-all active:scale-95"
            >
                Aceitar e pedir horário
            </button>
        );
    }

    return (
        <form
            onSubmit={submit}
            noValidate
            className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
        >
            {phases.length > 1 && (
                <fieldset className="space-y-1">
                    <legend className="text-sm font-medium text-zinc-800">O que você quer fazer?</legend>
                    {phases.map((phase) => (
                        <label key={phase.phase} className="flex min-h-11 items-center gap-3 text-sm text-zinc-700">
                            <input
                                type="checkbox"
                                checked={data.phases.includes(phase.phase)}
                                onChange={() => toggle(phase.phase)}
                                className="size-5 accent-[#C18080]"
                            />
                            Fase {phase.phase}
                            <span className="ms-auto font-medium">{phase.total}</span>
                        </label>
                    ))}
                </fieldset>
            )}

            <VisitPreferenceFields
                id="quote"
                value={data}
                errors={errors}
                onChange={(change) => setData((current) => ({ ...current, ...change }))}
            />

            <FieldError>{errors.phases}</FieldError>

            <p className="text-xs leading-relaxed text-zinc-500">
                O horário será combinado com você. O valor pode ser ajustado após a avaliação presencial.
            </p>

            <div className="flex gap-2">
                <button
                    type="submit"
                    disabled={processing || data.phases.length === 0}
                    className="min-h-11 flex-1 rounded-xl bg-[#C18080] px-4 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                >
                    Aceitar {money.format(total / 100)}
                </button>
                <button
                    type="button"
                    onClick={() => setOpen(false)}
                    className="min-h-11 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600"
                >
                    Cancelar
                </button>
            </div>
        </form>
    );
}
