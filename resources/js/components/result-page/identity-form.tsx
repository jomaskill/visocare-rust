import { useForm } from '@inertiajs/react';
import { LockKeyhole } from 'lucide-react';

import { Field, FieldError, Input, Label } from '@/components/form';
import { StepHeader } from '@/components/public-signing/status-card';
import { formatCpf } from '@/lib/masks';

/** The visitor proves they are the patient before the page says anything about them. */
export function IdentityForm({ token, professionalName }: { token: string; professionalName: string }) {
    const { data, setData, post, processing, errors } = useForm({ cpf: '', birth_date: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post(`/meu-resultado/${token}/identidade`);
    }

    return (
        <form
            onSubmit={submit}
            noValidate
            className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
        >
            <StepHeader icon={LockKeyhole} title="Meu Resultado" subtitle={professionalName} />

            <p className="text-sm leading-relaxed text-zinc-600">
                Esta página é particular. Confirme seus dados para abrir.
            </p>

            <Field>
                <Label htmlFor="cpf">CPF</Label>
                <Input
                    id="cpf"
                    value={data.cpf}
                    onChange={(event) => setData('cpf', formatCpf(event.target.value))}
                    placeholder="000.000.000-00"
                    inputMode="numeric"
                    invalid={!!errors.cpf}
                />
                <FieldError>{errors.cpf}</FieldError>
            </Field>

            <Field>
                <Label htmlFor="birth_date">Data de nascimento</Label>
                <Input
                    id="birth_date"
                    type="date"
                    value={data.birth_date}
                    onChange={(event) => setData('birth_date', event.target.value)}
                    invalid={!!errors.birth_date}
                />
                <FieldError>{errors.birth_date}</FieldError>
            </Field>

            <button
                type="submit"
                disabled={processing}
                className="min-h-11 w-full rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95 disabled:opacity-60"
            >
                Abrir minha página
            </button>
        </form>
    );
}
