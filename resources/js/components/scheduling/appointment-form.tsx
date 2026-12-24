import { router, useForm } from '@inertiajs/react';
import { TriangleAlert } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import { toast } from 'sonner';

import { Field, FieldError, Input, Label, Select } from '@/components/form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import { cn } from '@/lib/utils';

export type VisitType = 'procedimento' | 'avaliacao' | 'retorno';

/** A visit already on the agenda, as the dialog needs it to edit it. */
export interface EditableAppointment {
    id: number;
    patientName: string;
    scheduledOn: string;
    /** `HH:MM` in Brasília time, or `null` for an untimed visit. */
    startsAt: string | null;
    durationMinutes: number;
    visitType: VisitType;
    category: string | null;
}

/**
 * What opens the dialog. Booking may arrive with the patient, day, time or
 * kind of visit already chosen, as the Livewire `open-appointment-form`
 * event allowed; passing `appointment` edits that visit instead.
 */
export interface AppointmentFormTarget {
    patient?: { id: number; name: string };
    scheduledOn?: string;
    startsAt?: string;
    visitType?: VisitType;
    category?: string;
    /** The accepted orçamento the visit is booked for. */
    treatmentPlanId?: number;
    appointment?: EditableAppointment;
}

/**
 * The visit as saved now, for the dialog to edit, or `null` once it is gone
 * or belongs to another professional.
 */
export async function loadEditableAppointment(appointmentId: number): Promise<EditableAppointment | null> {
    const response = await fetch(`/appointments/${appointmentId}/edit`, { headers: { Accept: 'application/json' } });

    if (response.status === 404) {
        return null;
    }

    if (!response.ok) {
        throw new Error(`Could not load appointment ${appointmentId}`);
    }

    return (await response.json()) as EditableAppointment;
}

/**
 * The Livewire `edit-appointment` listener: opens the dialog on the visit as
 * saved now, or says it is gone and refreshes the page.
 */
export async function openAppointmentForEditing(appointmentId: number, open: (target: AppointmentFormTarget) => void) {
    const appointment = await loadEditableAppointment(appointmentId).catch(() => undefined);

    if (appointment === undefined) {
        toast.error('Não foi possível abrir este agendamento.');
    } else if (appointment === null) {
        toast.warning('Este agendamento não existe mais.');
        router.reload();
    } else {
        open({ appointment });
    }
}

export interface PatientChoice {
    id: number;
    name: string;
}

export const visitTypes: { value: VisitType; label: string }[] = [
    { value: 'procedimento', label: 'Procedimento' },
    { value: 'avaliacao', label: 'Avaliação' },
    { value: 'retorno', label: 'Retorno' },
];

/** `ProcedureCategory::ALL` with its labels, in the PHP enum's order. */
export const categories: { value: string; label: string }[] = [
    { value: 'toxina_botulinica', label: 'Toxina Botulínica' },
    { value: 'bio_stimulator', label: 'Bio-estimulador' },
    { value: 'lips_filling', label: 'Preenchimento Labial' },
    { value: 'facial_filling', label: 'Preenchimento Facial' },
    { value: 'skinbooster', label: 'Skinbooster' },
    { value: 'microagulhamento', label: 'Microagulhamento' },
    { value: 'pdo_liso', label: 'Fio de PDO Liso' },
    { value: 'pdo_farpado', label: 'Fio de PDO Farpado' },
    { value: 'peel', label: 'Peeling' },
    { value: 'laser', label: 'Laser / Energia' },
    { value: 'melasma', label: 'Melasma' },
    { value: 'lipo_enzimatica', label: 'Lipo Enzimática' },
    { value: 'other', label: 'Outro' },
];

interface AppointmentFields {
    patient_id: number | null;
    scheduled_on: string;
    without_time: boolean;
    starts_at: string;
    duration_minutes: number | '';
    visit_type: VisitType;
    category: string;
    treatment_plan_id: number | null;
}

function fieldsFor(target: AppointmentFormTarget, today: string): AppointmentFields {
    const editing = target.appointment;

    if (editing) {
        return {
            patient_id: null,
            scheduled_on: editing.scheduledOn,
            without_time: editing.startsAt === null,
            starts_at: editing.startsAt ?? '',
            duration_minutes: editing.durationMinutes,
            visit_type: editing.visitType,
            category: editing.category ?? '',
            treatment_plan_id: null,
        };
    }

    return {
        patient_id: target.patient?.id ?? null,
        scheduled_on: target.scheduledOn ?? today,
        without_time: false,
        starts_at: target.startsAt ?? '',
        duration_minutes: 60,
        visit_type: target.visitType ?? 'procedimento',
        category: target.category ?? '',
        treatment_plan_id: target.treatmentPlanId ?? null,
    };
}

/**
 * The Livewire `scheduling.appointment-form` modal: books a visit, or edits
 * one already on the agenda. `today` is the professional's date in Brasília.
 */
export function AppointmentForm({
    target,
    today,
    onClose,
}: {
    target: AppointmentFormTarget | null;
    today: string;
    onClose: () => void;
}) {
    const { data, setData, transform, post, put, processing, errors, clearErrors } = useForm<AppointmentFields>(
        fieldsFor({}, today),
    );
    const [patientName, setPatientName] = useState('');
    const editing = target?.appointment;
    const warning = useOverlapWarning(target !== null, data, editing?.id);

    useEffect(() => {
        if (target) {
            setData(fieldsFor(target, today));
            setPatientName(target.appointment?.patientName ?? target.patient?.name ?? '');
            clearErrors();
        }
    }, [target]);

    function close() {
        clearErrors();
        onClose();
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        transform((fields) => ({ ...fields, starts_at: fields.without_time ? '' : fields.starts_at }));

        const options = { preserveScroll: true, onSuccess: close };

        if (editing) {
            put(`/appointments/${editing.id}`, options);
        } else {
            post('/appointments', options);
        }
    }

    const appointmentError = (errors as Record<string, string | undefined>).appointment;

    return (
        <Dialog open={target !== null} onOpenChange={(open) => !open && close()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-2xl overflow-y-auto rounded-2xl p-3 sm:w-full sm:max-w-2xl sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-4">
                    <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                        {editing ? 'Editar agendamento' : 'Novo agendamento'}
                    </DialogTitle>

                    {editing ? (
                        <Field>
                            <Label htmlFor="appointment-patient">Paciente</Label>
                            <Input id="appointment-patient" value={patientName} disabled />
                        </Field>
                    ) : (
                        <Field>
                            <Label htmlFor="appointment-patient">Paciente</Label>
                            <PatientPicker
                                id="appointment-patient"
                                selected={data.patient_id === null ? null : { id: data.patient_id, name: patientName }}
                                invalid={!!errors.patient_id}
                                onSelect={(patient) => {
                                    setData('patient_id', patient?.id ?? null);
                                    setPatientName(patient?.name ?? '');
                                }}
                            />
                            <FieldError>{errors.patient_id}</FieldError>
                        </Field>
                    )}

                    <Field>
                        <Label htmlFor="appointment-date">Data</Label>
                        <Input
                            id="appointment-date"
                            type="date"
                            value={data.scheduled_on}
                            onChange={(event) => setData('scheduled_on', event.target.value)}
                            invalid={!!errors.scheduled_on}
                        />
                        <FieldError>{errors.scheduled_on}</FieldError>
                    </Field>

                    <Switch
                        label="Sem horário"
                        checked={data.without_time}
                        onChange={(checked) => setData('without_time', checked)}
                    />

                    <div className="grid gap-4 sm:grid-cols-2">
                        {data.without_time ? (
                            <p className="text-sm text-zinc-400">Dia inteiro, sem horário definido</p>
                        ) : (
                            <Field>
                                <Label htmlFor="appointment-time">Horário</Label>
                                <Input
                                    id="appointment-time"
                                    type="time"
                                    value={data.starts_at}
                                    onChange={(event) => setData('starts_at', event.target.value)}
                                    invalid={!!errors.starts_at}
                                />
                                <FieldError>{errors.starts_at}</FieldError>
                            </Field>
                        )}

                        <Field>
                            <Label htmlFor="appointment-duration">Duração (minutos)</Label>
                            <Input
                                id="appointment-duration"
                                type="number"
                                step={15}
                                min={5}
                                value={data.duration_minutes}
                                onChange={(event) =>
                                    setData(
                                        'duration_minutes',
                                        event.target.value === '' ? '' : event.target.valueAsNumber,
                                    )
                                }
                                invalid={!!errors.duration_minutes}
                            />
                            <FieldError>{errors.duration_minutes}</FieldError>
                        </Field>
                    </div>

                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field>
                            <Label htmlFor="appointment-visit-type">Tipo de visita</Label>
                            <Select
                                id="appointment-visit-type"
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
                            <Label htmlFor="appointment-category">Categoria</Label>
                            <Select
                                id="appointment-category"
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

                    {warning && (
                        <div
                            role="status"
                            className="flex items-start gap-2 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm font-medium text-amber-800"
                        >
                            <TriangleAlert aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
                            {warning}
                        </div>
                    )}

                    <FieldError>{appointmentError}</FieldError>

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
                            Salvar
                        </button>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}

/** Asks the server whether the chosen slot clashes, as the Livewire form did on every change. */
function useOverlapWarning(open: boolean, data: AppointmentFields, appointmentId: number | undefined) {
    const [warning, setWarning] = useState<string | null>(null);
    const { scheduled_on, starts_at, duration_minutes, without_time } = data;

    useEffect(() => {
        setWarning(null);

        if (
            !open ||
            without_time ||
            scheduled_on === '' ||
            starts_at === '' ||
            duration_minutes === '' ||
            duration_minutes < 5
        ) {
            return;
        }

        const controller = new AbortController();
        const query = new URLSearchParams({
            scheduled_on,
            starts_at,
            duration_minutes: String(duration_minutes),
        });

        if (appointmentId !== undefined) {
            query.set('appointment', String(appointmentId));
        }

        fetch(`/appointments/conflict?${query}`, {
            headers: { Accept: 'application/json' },
            signal: controller.signal,
        })
            .then((response) => response.json() as Promise<{ warning: string | null }>)
            .then((body) => setWarning(body.warning))
            .catch(() => {});

        return () => controller.abort();
    }, [open, scheduled_on, starts_at, duration_minutes, without_time, appointmentId]);

    return warning;
}

function Switch({
    label,
    checked,
    onChange,
}: {
    label: string;
    checked: boolean;
    onChange: (checked: boolean) => void;
}) {
    const id = useId();

    return (
        <div className="flex items-center gap-3">
            <button
                id={id}
                type="button"
                role="switch"
                aria-checked={checked}
                onClick={() => onChange(!checked)}
                className={cn(
                    'relative inline-flex h-5 w-8 shrink-0 items-center rounded-full transition-colors',
                    checked ? 'bg-[#C18080]' : 'bg-zinc-800/15',
                )}
            >
                <span
                    className={cn(
                        'size-3.5 rounded-full bg-white shadow-sm transition-transform',
                        checked ? 'translate-x-4' : 'translate-x-0.75',
                    )}
                />
            </button>
            <label htmlFor={id} className="text-sm font-medium text-zinc-800">
                {label}
            </label>
        </div>
    );
}

/** The patient combobox: searches the professional's active patients by name. */
export function PatientPicker({
    id,
    selected,
    invalid,
    onSelect,
}: {
    id: string;
    selected: PatientChoice | null;
    invalid: boolean;
    onSelect: (patient: PatientChoice | null) => void;
}) {
    const [term, setTerm] = useState(selected?.name ?? '');
    const [results, setResults] = useState<PatientChoice[]>([]);
    const [open, setOpen] = useState(false);
    const listId = `${id}-options`;

    useEffect(() => {
        setTerm(selected?.name ?? '');
    }, [selected?.id]);

    useEffect(() => {
        if (!open) {
            return;
        }

        const controller = new AbortController();
        const timer = window.setTimeout(() => {
            fetch(`/scheduling/patients?${new URLSearchParams({ busca: term })}`, {
                headers: { Accept: 'application/json' },
                signal: controller.signal,
            })
                .then((response) => response.json() as Promise<PatientChoice[]>)
                .then(setResults)
                .catch(() => {});
        }, 250);

        return () => {
            window.clearTimeout(timer);
            controller.abort();
        };
    }, [term, open]);

    function choose(patient: PatientChoice) {
        onSelect(patient);
        setTerm(patient.name);
        setOpen(false);
    }

    return (
        <div className="relative">
            <Input
                id={id}
                role="combobox"
                aria-expanded={open}
                aria-controls={listId}
                aria-autocomplete="list"
                autoComplete="off"
                placeholder="Buscar paciente..."
                value={term}
                invalid={invalid}
                onFocus={() => setOpen(true)}
                onBlur={() => setOpen(false)}
                onChange={(event) => {
                    setTerm(event.target.value);
                    setOpen(true);

                    if (selected) {
                        onSelect(null);
                    }
                }}
            />
            {open && (
                <ul
                    id={listId}
                    role="listbox"
                    className="absolute z-10 mt-1 max-h-60 w-full overflow-y-auto rounded-lg border border-zinc-200 bg-white py-1 shadow-lg"
                >
                    {results.length === 0 ? (
                        <li className="px-3 py-2 text-sm text-zinc-400">Nenhum paciente encontrado</li>
                    ) : (
                        results.map((patient) => (
                            <li key={patient.id} role="option" aria-selected={patient.id === selected?.id}>
                                <button
                                    type="button"
                                    onMouseDown={(event) => event.preventDefault()}
                                    onClick={() => choose(patient)}
                                    className="block w-full px-3 py-2 text-start text-sm text-zinc-700 hover:bg-zinc-50"
                                >
                                    {patient.name}
                                </button>
                            </li>
                        ))
                    )}
                </ul>
            )}
        </div>
    );
}
