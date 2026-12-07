import { router, useForm } from '@inertiajs/react';
import { ArrowLeft, CalendarDays, Camera, Check, FileText, Info, X } from 'lucide-react';
import { Fragment, type ReactNode, useEffect, useRef, useState } from 'react';

import { Description, Field, FieldError, Input, Label, Select, Textarea } from '@/components/form';
import { photoLabels, type PhotoLabel } from '@/components/patients/photo-upload';
import { FaceMarkingPad } from '@/components/treatment-plans/face-marking-pad';
import AppLayout from '@/layouts/app';
import { type Marker, serializeForWire } from '@/lib/face-marking';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

interface Choice {
    value: string;
    label: string;
}

interface Props {
    patient: { id: number; name: string };
    today: string;
    /** The agenda visit the procedure is recorded for, from "Registrar procedimento". */
    appointment: { id: number; procedure_date: string; category: string | null } | null;
    categories: Choice[];
    /** The categories with a consent term of their own to sign after saving. */
    agreementCategories: string[];
    paymentMethods: Choice[];
    inks: string[];
    /** Only sent when the return step asks for it with a partial reload. */
    expectedReturn?: string | null;
}

/** The Livewire wizard's steps; the return plan also holds the summary. */
const steps = ['Detalhes', 'Fotos', 'Consentimento', 'Retorno'] as const;

const detailFields = [
    'title',
    'category',
    'procedure_date',
    'price',
    'payment_method',
    'paid',
    'description',
    'markers',
];

interface StagedPhoto {
    key: string;
    file: File;
    preview: string;
    label: PhotoLabel;
}

/** The first label no staged photo uses yet, so photos go Antes, Depois, ... */
function nextLabel(staged: StagedPhoto[]): PhotoLabel {
    const used = new Set(staged.map((photo) => photo.label));

    return (Object.keys(photoLabels) as PhotoLabel[]).find((label) => !used.has(label)) ?? 'antes';
}

/** The Livewire `procedures.create` wizard. */
export default function Create({
    patient,
    today,
    appointment,
    categories,
    agreementCategories,
    paymentMethods,
    inks,
    expectedReturn,
}: Props) {
    const [step, setStep] = useState(1);
    const [markers, setMarkers] = useState<Marker[]>([]);
    const [detailsPrefilled, setDetailsPrefilled] = useState(appointment?.category != null);
    const [photos, setPhotos] = useState<StagedPhoto[]>([]);
    const [processing, setProcessing] = useState(false);
    const [previewing, setPreviewing] = useState(false);
    const previews = useRef<string[]>([]);
    const { data, setData, errors, setError, clearErrors } = useForm({
        title: '',
        category: appointment?.category ?? 'toxina_botulinica',
        procedure_date: appointment?.procedure_date ?? today,
        price: '',
        payment_method: '',
        paid: false,
        description: '',
    });

    const categoryLabel = categories.find((category) => category.value === data.category)?.label;

    useEffect(() => () => previews.current.forEach((url) => URL.revokeObjectURL(url)), []);

    function stage(files: FileList | null) {
        setPhotos((current) => {
            const staged = [...current];

            for (const file of Array.from(files ?? [])) {
                const preview = URL.createObjectURL(file);
                previews.current.push(preview);
                staged.push({ key: crypto.randomUUID(), file, preview, label: nextLabel(staged) });
            }

            return staged;
        });
    }

    function relabel(key: string, label: PhotoLabel) {
        setPhotos((current) => current.map((photo) => (photo.key === key ? { ...photo, label } : photo)));
    }

    function planReturn() {
        setStep(4);
        router.reload({
            only: ['expectedReturn'],
            data: { category: data.category, procedure_date: data.procedure_date },
            onStart: () => setPreviewing(true),
            onFinish: () => setPreviewing(false),
        });
    }

    function back() {
        if (step > 1) {
            setStep(step - 1);
        } else {
            window.history.back();
        }
    }

    function save() {
        const form = new FormData();

        Object.entries(data).forEach(([field, value]) => {
            form.append(field, typeof value === 'boolean' ? (value ? '1' : '0') : value);
        });

        form.append('markers', JSON.stringify(serializeForWire(markers)));

        photos.forEach((photo) => {
            form.append('photos[]', photo.file);
            form.append('labels[]', photo.label);
        });

        if (appointment !== null) {
            form.append('appointment_id', String(appointment.id));
        }

        clearErrors();
        router.post(`/patients/${patient.id}/procedures`, form, {
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: (failed) => {
                setError(failed as Partial<Record<keyof typeof data, string>>);
                const details = Object.keys(failed).some((field) => detailFields.includes(field));

                if (details) {
                    setDetailsPrefilled(false);
                }

                setStep(details ? 1 : 2);
            },
        });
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
                    <>
                        <form
                            id="procedure-details"
                            noValidate
                            onSubmit={(event) => {
                                event.preventDefault();
                                setStep(2);
                            }}
                            className="space-y-5"
                        >
                            {detailsPrefilled && (
                                <div className="flex items-start justify-between gap-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                                    <div>
                                        <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                                            Detalhes do agendamento
                                        </p>
                                        <p className="mt-1 text-sm font-medium text-charcoal">
                                            {shortDate(data.procedure_date)} · {categoryLabel}
                                            {data.title !== '' && ` · ${data.title}`}
                                        </p>
                                    </div>
                                    <button
                                        type="button"
                                        onClick={() => setDetailsPrefilled(false)}
                                        className="shrink-0 rounded-lg px-2.5 py-1.5 text-sm font-medium text-zinc-600 transition-colors hover:bg-zinc-100 hover:text-zinc-800"
                                    >
                                        Editar detalhes
                                    </button>
                                </div>
                            )}

                            <div
                                className={cn(
                                    'space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm',
                                    detailsPrefilled && 'hidden',
                                )}
                            >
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
                        </form>

                        {/* Outside the form, so Enter in the pad's text field never skips ahead. */}
                        <div>
                            <FaceMarkingPad
                                markers={markers}
                                onChange={setMarkers}
                                defaultBackgroundUrl="/face-draw.webp"
                                services={false}
                                textColors={inks}
                                inks={inks}
                            />
                            <FieldError>{(errors as Record<string, string>).markers}</FieldError>
                        </div>

                        <button
                            type="submit"
                            form="procedure-details"
                            className="w-full rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95"
                        >
                            Continuar — Fotos
                        </button>
                    </>
                )}

                {step === 2 && (
                    <>
                        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <div>
                                <h2 className="font-serif text-base font-semibold text-charcoal">Fotos</h2>
                                <p className="mt-0.5 text-xs text-zinc-400">
                                    Adicione fotos do procedimento — a primeira vira "Antes", a segunda "Depois" e assim
                                    por diante
                                </p>
                            </div>

                            <label className="flex cursor-pointer flex-col items-center justify-center gap-3 rounded-2xl border-2 border-dashed border-[#DBCAC5] bg-[#FAF5F5] p-6 transition-colors hover:bg-[#F3ECEC] active:scale-[0.98]">
                                <span className="flex size-12 items-center justify-center rounded-full border border-[#DBCAC5] bg-white">
                                    <Camera aria-hidden="true" className="size-6 text-[#C18080]" />
                                </span>
                                <span className="text-center">
                                    <span className="block text-sm font-medium text-charcoal">
                                        Tirar foto ou escolher da galeria
                                    </span>
                                    <span className="mt-0.5 block text-xs text-zinc-400">
                                        Múltiplas fotos suportadas · Max 20MB cada
                                    </span>
                                </span>
                                <input
                                    type="file"
                                    accept="image/*"
                                    multiple
                                    className="sr-only"
                                    onChange={(event) => {
                                        stage(event.target.files);
                                        event.target.value = '';
                                    }}
                                />
                            </label>

                            <FieldError>{(errors as Record<string, string>).photos}</FieldError>

                            {photos.length > 0 && (
                                <div className="grid grid-cols-2 gap-3">
                                    {photos.map((photo) => (
                                        <div key={photo.key} className="space-y-2">
                                            <div className="relative aspect-square overflow-hidden rounded-xl bg-zinc-100">
                                                <img
                                                    src={photo.preview}
                                                    alt="Foto"
                                                    className="size-full object-cover"
                                                />
                                                <button
                                                    type="button"
                                                    onClick={() =>
                                                        setPhotos((current) =>
                                                            current.filter((staged) => staged.key !== photo.key),
                                                        )
                                                    }
                                                    aria-label="Remover foto"
                                                    className="absolute top-1.5 right-1.5 flex size-6 items-center justify-center rounded-full bg-black/50 text-white transition-colors hover:bg-black/70"
                                                >
                                                    <X aria-hidden="true" className="size-3.5" />
                                                </button>
                                            </div>
                                            <Select
                                                aria-label="Rótulo da foto"
                                                value={photo.label}
                                                onChange={(event) =>
                                                    relabel(photo.key, event.target.value as PhotoLabel)
                                                }
                                            >
                                                {Object.entries(photoLabels).map(([value, name]) => (
                                                    <option key={value} value={value}>
                                                        {name}
                                                    </option>
                                                ))}
                                            </Select>
                                        </div>
                                    ))}
                                </div>
                            )}
                        </div>

                        <div className="flex gap-3">
                            <button
                                type="button"
                                onClick={() => setStep(3)}
                                className="flex-1 rounded-2xl bg-zinc-100 py-3.5 text-base font-medium text-zinc-600 transition-all active:scale-95"
                            >
                                Pular
                            </button>
                            <button
                                type="button"
                                onClick={() => setStep(3)}
                                className="flex-1 rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95"
                            >
                                Continuar
                            </button>
                        </div>
                    </>
                )}

                {step === 3 && (
                    <>
                        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <div>
                                <h2 className="font-serif text-base font-semibold text-charcoal">
                                    Termo de Consentimento
                                </h2>
                                <p className="mt-0.5 text-xs text-zinc-400">
                                    O termo pode ser assinado agora ou após salvar o procedimento
                                </p>
                            </div>

                            {agreementCategories.includes(data.category) ? (
                                <div className="flex items-start gap-3 rounded-xl bg-[#FAF5F5] p-4">
                                    <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-[#DBCAC5]">
                                        <FileText aria-hidden="true" className="size-4 text-[#C18080]" />
                                    </span>
                                    <div>
                                        <p className="text-sm font-medium text-charcoal">
                                            Termo disponível para esta categoria
                                        </p>
                                        <p className="mt-0.5 text-xs text-zinc-500">
                                            Após salvar o procedimento, acesse o prontuário do paciente para coletar a
                                            assinatura digital.
                                        </p>
                                    </div>
                                </div>
                            ) : (
                                <div className="flex items-start gap-3 rounded-xl bg-zinc-50 p-4">
                                    <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-zinc-100">
                                        <Info aria-hidden="true" className="size-4 text-zinc-400" />
                                    </span>
                                    <div>
                                        <p className="text-sm font-medium text-zinc-600">
                                            Sem termo específico para esta categoria
                                        </p>
                                        <p className="mt-0.5 text-xs text-zinc-400">
                                            {`Nenhum termo de consentimento obrigatório para "${categoryLabel ?? data.category}".`}
                                        </p>
                                    </div>
                                </div>
                            )}
                        </div>

                        <div className="flex gap-3">
                            <button
                                type="button"
                                onClick={planReturn}
                                className="flex-1 rounded-2xl bg-zinc-100 py-3.5 text-base font-medium text-zinc-600 transition-all active:scale-95"
                            >
                                Pular
                            </button>
                            <button
                                type="button"
                                onClick={planReturn}
                                className="flex-1 rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95"
                            >
                                Continuar
                            </button>
                        </div>
                    </>
                )}

                {step === 4 && (
                    <>
                        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <div>
                                <h2 className="font-serif text-base font-semibold text-charcoal">Plano de Retorno</h2>
                                <p className="mt-0.5 text-xs text-zinc-400">
                                    Retorno estimado com base na categoria do procedimento
                                </p>
                            </div>

                            {previewing || expectedReturn === undefined ? (
                                <div aria-busy="true" className="h-16 animate-pulse rounded-xl bg-zinc-50" />
                            ) : expectedReturn ? (
                                <div className="flex items-center gap-3 rounded-xl bg-[#FAF5F5] p-4">
                                    <span className="flex size-8 shrink-0 items-center justify-center rounded-full bg-[#DBCAC5]">
                                        <CalendarDays aria-hidden="true" className="size-4 text-[#C18080]" />
                                    </span>
                                    <div>
                                        <p className="text-xs font-medium tracking-wider text-zinc-500 uppercase">
                                            Retorno esperado
                                        </p>
                                        <p className="mt-0.5 text-sm font-semibold text-charcoal">{expectedReturn}</p>
                                    </div>
                                </div>
                            ) : (
                                <div className="flex items-center gap-3 rounded-xl bg-zinc-50 p-4">
                                    <Info aria-hidden="true" className="size-5 shrink-0 text-zinc-400" />
                                    <p className="text-sm text-zinc-400">Sem retorno previsto para esta categoria</p>
                                </div>
                            )}

                            <p className="text-xs text-zinc-400">
                                Após salvar, você pode registrar datas de retorno concretas diretamente no prontuário do
                                paciente.
                            </p>
                        </div>

                        <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                            <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">Resumo</p>
                            <dl className="space-y-2">
                                <SummaryRow term="Procedimento">{data.title.trim() || categoryLabel}</SummaryRow>
                                <SummaryRow term="Categoria">{categoryLabel ?? '—'}</SummaryRow>
                                <SummaryRow term="Data">{longDate(data.procedure_date)}</SummaryRow>
                                {data.price && <SummaryRow term="Valor">R$ {data.price}</SummaryRow>}
                                {photos.length > 0 && <SummaryRow term="Fotos">{photos.length} foto(s)</SummaryRow>}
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

/** `14/04/2026`, read from the date input's `2026-04-14`. */
function shortDate(value: string) {
    const [year, month, day] = value.split('-');

    return year && month && day ? `${day}/${month}/${year}` : '—';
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
