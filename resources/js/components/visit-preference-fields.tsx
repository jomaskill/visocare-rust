import { Field, FieldError, Label, Optional, Select, Textarea } from '@/components/form';
import { cn } from '@/lib/utils';

export interface VisitPreference {
    preferred_days: string[];
    preferred_period: string;
    note: string;
}

export const noPreference: VisitPreference = { preferred_days: [], preferred_period: 'qualquer', note: '' };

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

/** When a patient can come, asked without showing them the professional's agenda. */
export function VisitPreferenceFields({
    id,
    value,
    errors,
    onChange,
}: {
    /** Keeps the controls' ids apart when a page shows more than one form. */
    id: string;
    value: VisitPreference;
    errors: Partial<Record<keyof VisitPreference, string>>;
    onChange: (change: Partial<VisitPreference>) => void;
}) {
    function toggle(day: string) {
        onChange({
            preferred_days: value.preferred_days.includes(day)
                ? value.preferred_days.filter((chosen) => chosen !== day)
                : [...value.preferred_days, day],
        });
    }

    return (
        <>
            <fieldset className="space-y-2">
                <legend className="text-sm font-medium text-zinc-800">Quais dias são melhores?</legend>
                <div className="flex flex-wrap gap-2">
                    {days.map((day) => {
                        const chosen = value.preferred_days.includes(day.value);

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
                <Label htmlFor={`period-${id}`}>Período</Label>
                <Select
                    id={`period-${id}`}
                    value={value.preferred_period}
                    onChange={(event) => onChange({ preferred_period: event.target.value })}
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
                <Label htmlFor={`note-${id}`}>
                    Recado <Optional />
                </Label>
                <Textarea
                    id={`note-${id}`}
                    value={value.note}
                    onChange={(event) => onChange({ note: event.target.value })}
                    rows={3}
                    maxLength={500}
                    invalid={!!errors.note}
                />
                <FieldError>{errors.note}</FieldError>
            </Field>
        </>
    );
}
