import { useForm } from '@inertiajs/react';

import { Field, FieldError, Input, Label, Optional, Select } from '@/components/form';

export type FollowUpStatus = 'a_contatar' | 'aguardando_resposta' | 'sem_interesse';

export interface FollowUp {
    status: FollowUpStatus;
    contactOn: string;
    statuses: { value: FollowUpStatus; label: string }[];
}

/** The Livewire record's "Acompanhamento" card: the follow-up state and the next contact date. */
export function FollowUpPanel({ patientId, followUp }: { patientId: number; followUp: FollowUp }) {
    const { data, setData, put, processing, errors } = useForm({
        status: followUp.status,
        contact_on: followUp.contactOn,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        put(`/patients/${patientId}/follow-up`, { preserveScroll: true });
    }

    return (
        <form
            onSubmit={submit}
            noValidate
            data-follow-up
            className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
        >
            <div className="p-4 pb-3">
                <h2 className="font-serif font-semibold text-charcoal">Acompanhamento</h2>
                <p className="mt-0.5 text-xs text-zinc-400">Onde este paciente está na retomada de contato.</p>
            </div>

            <div className="space-y-3 px-4 pb-4">
                <Field>
                    <Label htmlFor="follow-up-status">Estado</Label>
                    <Select
                        id="follow-up-status"
                        value={data.status}
                        onChange={(event) => setData('status', event.target.value as FollowUpStatus)}
                        invalid={!!errors.status}
                    >
                        {followUp.statuses.map((status) => (
                            <option key={status.value} value={status.value}>
                                {status.label}
                            </option>
                        ))}
                    </Select>
                    <FieldError>{errors.status}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="follow-up-contact-on">
                        Contactar novamente em <Optional />
                    </Label>
                    <Input
                        id="follow-up-contact-on"
                        type="date"
                        value={data.contact_on}
                        onChange={(event) => setData('contact_on', event.target.value)}
                        invalid={!!errors.contact_on}
                    />
                    <FieldError>{errors.contact_on}</FieldError>
                </Field>

                <button
                    type="submit"
                    disabled={processing}
                    className="min-h-11 w-full rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                >
                    Salvar acompanhamento
                </button>
            </div>
        </form>
    );
}
