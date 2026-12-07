import { useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Badge } from '@/components/badge';
import { Field, FieldError, Label, Select } from '@/components/form';
import { PatientPicker, type VisitType, categories, visitTypes } from '@/components/scheduling/appointment-form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/lib/utils';

/** An event added straight in Google Agenda that still needs its patient. */
export interface UnlinkedSlot {
    id: number;
    title: string;
    /** `HH:MM` in Brasília time, or `null` for an all-day event. */
    time: string | null;
    durationMinutes: number;
}

interface LinkFields {
    patient_id: number | null;
    visit_type: VisitType;
    category: string;
}

const blank: LinkFields = {
    patient_id: null,
    visit_type: 'procedimento',
    category: '',
};

/**
 * The Livewire `scheduling.link-google-slot-form` modal: picks the patient
 * a Google event is for, which turns the event into their appointment.
 */
export function LinkGoogleSlotForm({ slot, onClose }: { slot: UnlinkedSlot | null; onClose: () => void }) {
    const { data, setData, post, processing, errors, clearErrors } = useForm<LinkFields>(blank);
    const [patientName, setPatientName] = useState('');

    useEffect(() => {
        if (slot) {
            setData(blank);
            setPatientName('');
            clearErrors();
        }
    }, [slot]);

    function close() {
        clearErrors();
        onClose();
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        if (slot) {
            post(`/unlinked-google-slots/${slot.id}/links`, {
                preserveScroll: true,
                onSuccess: close,
            });
        }
    }

    const slotError = (errors as Record<string, string | undefined>).slot;

    return (
        <Dialog open={slot !== null} onOpenChange={(open) => !open && close()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-2xl overflow-y-auto rounded-2xl p-3 sm:w-full sm:max-w-2xl sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-4">
                    <div>
                        <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                            Vincular paciente
                        </DialogTitle>
                        <p className="text-sm text-zinc-400">A vincular · {slot?.title}</p>
                    </div>

                    <Field>
                        <Label htmlFor="link-slot-patient">Paciente</Label>
                        <PatientPicker
                            id="link-slot-patient"
                            selected={data.patient_id === null ? null : { id: data.patient_id, name: patientName }}
                            invalid={!!errors.patient_id}
                            onSelect={(patient) => {
                                setData('patient_id', patient?.id ?? null);
                                setPatientName(patient?.name ?? '');
                            }}
                        />
                        <FieldError>{errors.patient_id}</FieldError>
                    </Field>

                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field>
                            <Label htmlFor="link-slot-visit-type">Tipo de visita</Label>
                            <Select
                                id="link-slot-visit-type"
                                value={data.visit_type}
                                onChange={(event) => setData('visit_type', event.target.value as VisitType)}
                                invalid={!!errors.visit_type}
                            >
                                {visitTypes.map((type) => (
                                    <option key={type.value} value={type.value}>
                                        {type.label}
                                    </option>
                                ))}
                            </Select>
                            <FieldError>{errors.visit_type}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="link-slot-category">Categoria</Label>
                            <Select
                                id="link-slot-category"
                                value={data.category}
                                onChange={(event) => setData('category', event.target.value)}
                                invalid={!!errors.category}
                            >
                                <option value="">Sem categoria</option>
                                {categories.map((category) => (
                                    <option key={category.value} value={category.value}>
                                        {category.label}
                                    </option>
                                ))}
                            </Select>
                            <FieldError>{errors.category}</FieldError>
                        </Field>
                    </div>

                    <FieldError>{slotError}</FieldError>

                    <div className="flex justify-end gap-2">
                        <button
                            type="button"
                            onClick={close}
                            className="min-h-11 rounded-xl px-4 text-sm font-medium text-zinc-600 transition-colors hover:bg-zinc-100"
                        >
                            Cancelar
                        </button>
                        <button
                            type="submit"
                            disabled={processing}
                            className="min-h-11 rounded-xl bg-[#C18080] px-6 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                        >
                            Vincular
                        </button>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}

/** The Livewire `x-scheduling.unlinked-slot-card`, as the day detail lists it. */
export function UnlinkedSlotCard({
    slot,
    context = 'standalone',
    onLink,
}: {
    slot: UnlinkedSlot;
    context?: 'standalone' | 'today';
    onLink: (slot: UnlinkedSlot) => void;
}) {
    return (
        <div
            data-unlinked-slot-card
            data-unlinked-slot-context={context}
            className={cn(
                'space-y-1.5 bg-white p-4',
                context === 'today' ? 'border-b border-zinc-100' : 'rounded-2xl border border-dashed border-zinc-200',
            )}
        >
            <div className="min-w-0 flex-1">
                <Badge color="zinc">A vincular</Badge>

                <p className="truncate text-sm font-medium text-zinc-500">A vincular · {slot.title}</p>

                <div className="text-xs text-zinc-400">
                    {slot.time === null ? <Badge color="zinc">Sem horário</Badge> : slot.time}
                </div>
            </div>

            <button
                type="button"
                onClick={() => onLink(slot)}
                className="inline-flex h-8 items-center rounded-md border border-zinc-200 border-b-zinc-300/80 bg-white px-3 text-sm font-medium text-zinc-800 shadow-xs hover:bg-zinc-50"
            >
                Vincular paciente
            </button>
        </div>
    );
}
