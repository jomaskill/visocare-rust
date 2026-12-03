import { useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { Field, FieldError, Input, Label, Textarea } from '@/components/form';
import { blankIdentity, type IdentityValues, PatientIdentityFields } from '@/components/patient-identity-fields';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { formatPhone } from '@/lib/masks';

export interface PatientDetails extends IdentityValues {
    name: string;
    phone: string;
    notes: string;
}

const blankDetails: PatientDetails = { name: '', phone: '', ...blankIdentity, notes: '' };

/**
 * The Livewire new-patient modal and the patient page's "Editar Dados"
 * modal: the same fields, registering a patient or saving an existing one.
 */
export function PatientDialog({
    open,
    onOpenChange,
    patient,
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    patient?: { id: number; details: PatientDetails };
}) {
    const { data, setData, post, put, processing, errors, reset, clearErrors } = useForm(
        patient?.details ?? blankDetails,
    );

    useEffect(() => {
        if (open && patient) {
            setData(patient.details);
        }
    }, [open]);

    function close(next: boolean) {
        if (!next) {
            reset();
            clearErrors();
        }

        onOpenChange(next);
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        const options = { preserveScroll: true, onSuccess: () => close(false) };

        if (patient) {
            put(`/patients/${patient.id}`, options);
        } else {
            post('/patients', options);
        }
    }

    return (
        <Dialog open={open} onOpenChange={close}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-2xl overflow-y-auto rounded-2xl p-3 sm:w-full sm:max-w-2xl sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-2 sm:space-y-4">
                    <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                        {patient ? 'Editar Dados' : 'Novo Paciente'}
                    </DialogTitle>

                    <div className="grid grid-cols-1 gap-2 min-[390px]:grid-cols-2 sm:gap-4">
                        <Field>
                            <Label htmlFor="name">Nome</Label>
                            <Input
                                id="name"
                                value={data.name}
                                onChange={(event) => setData('name', event.target.value)}
                                placeholder="Nome completo"
                                invalid={!!errors.name}
                                className="h-8 py-1.5 text-sm"
                                required
                                autoFocus
                            />
                            <FieldError>{errors.name}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="phone">Telefone</Label>
                            <Input
                                id="phone"
                                type="tel"
                                value={data.phone}
                                onChange={(event) => setData('phone', formatPhone(event.target.value))}
                                placeholder="(11) 99999-9999"
                                inputMode="numeric"
                                invalid={!!errors.phone}
                                className="h-8 py-1.5 text-sm"
                            />
                            <FieldError>{errors.phone}</FieldError>
                        </Field>
                    </div>

                    <PatientIdentityFields
                        values={data}
                        errors={errors}
                        onChange={(field, value) => setData(field, value)}
                        compact
                    />

                    <Field>
                        <Label htmlFor="notes">Observações</Label>
                        <Textarea
                            id="notes"
                            value={data.notes}
                            onChange={(event) => setData('notes', event.target.value)}
                            placeholder="Alergias, histórico relevante..."
                            rows={2}
                            invalid={!!errors.notes}
                        />
                        <FieldError>{errors.notes}</FieldError>
                    </Field>

                    <div className="flex gap-2 pt-1 sm:gap-3">
                        <button
                            type="submit"
                            disabled={processing}
                            className="flex flex-1 items-center justify-center gap-2 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                        >
                            {processing && (
                                <svg aria-hidden="true" className="size-4 animate-spin" fill="none" viewBox="0 0 24 24">
                                    <circle
                                        className="opacity-25"
                                        cx="12"
                                        cy="12"
                                        r="10"
                                        stroke="currentColor"
                                        strokeWidth="4"
                                    />
                                    <path
                                        className="opacity-75"
                                        fill="currentColor"
                                        d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
                                    />
                                </svg>
                            )}
                            <span>{patient ? 'Salvar' : 'Salvar Paciente'}</span>
                        </button>
                        <button
                            type="button"
                            onClick={() => close(false)}
                            className="rounded-xl bg-zinc-100 px-4 py-2.5 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                        >
                            Cancelar
                        </button>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}
