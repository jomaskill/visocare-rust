import { router } from '@inertiajs/react';
import { ChevronLeft } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';
import { type PreparedDraft, PreparedLink } from '@/components/agreements/prepared-link';
import { FieldError, Input, Label } from '@/components/form';
import { formatMoney } from '@/lib/masks';

interface Props {
    patient: { id: number; name: string; phone: string | null };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    draft: PreparedDraft | null;
    preview: string;
    signing: SigningProps;
}

type Tipo = 'desistencia' | 'interrupcao';

interface Term {
    tipo: Tipo;
    tratamento: string;
    valor_devolucao: string;
    via_devolucao: string;
}

const LABEL = 'Desistência / Interrupção de Tratamento';

const required: Record<Exclude<keyof Term, 'tipo'>, string> = {
    tratamento: 'Informe o tratamento.',
    valor_devolucao: 'Informe o valor a devolver.',
    via_devolucao: 'Informe a via de devolução.',
};

const fieldClasses = 'rounded-xl border-zinc-200 bg-zinc-50 text-sm focus:ring-1 focus:ring-[#C18080]';

/**
 * The Livewire `patients.agreements.desistencia-interrupcao` page. The
 * clinic records a withdrawal, with the refund, or an interruption, then
 * either takes the signature at the counter or sends the patient a link.
 */
export default function Desistencia({ patient, signedAt, printUrl, draft, preview, signing }: Props) {
    const [step, setStep] = useState<'form' | 'signing'>('form');
    const [replacing, setReplacing] = useState(false);
    const [term, setTerm] = useState<Term>(() => termOf(draft));
    const [refreshing, setRefreshing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    const url = `/patients/${patient.id}/agreements/desistencia-interrupcao`;
    const saved = draft === null ? null : termOf(draft);
    const changed =
        saved === null || (Object.keys(term) as (keyof Term)[]).some((field) => term[field] !== saved[field]);

    function fill(field: keyof Term, value: string) {
        setTerm((current) => ({ ...current, [field]: value }));
    }

    function missing(): Record<string, string> {
        const fields: (keyof typeof required)[] =
            term.tipo === 'desistencia' ? ['tratamento', 'valor_devolucao', 'via_devolucao'] : ['tratamento'];

        return Object.fromEntries(
            fields.filter((field) => term[field].trim() === '').map((field) => [field, required[field]]),
        );
    }

    function proceed() {
        const blank = missing();
        setErrors(blank);

        if (Object.keys(blank).length > 0) {
            return;
        }

        setStep('signing');
        router.reload({
            only: ['preview'],
            data: { ...term },
            onStart: () => setRefreshing(true),
            onFinish: () => setRefreshing(false),
        });
    }

    function generateLink() {
        setErrors({});
        router.post(
            `${url}/draft`,
            { ...term },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => setErrors(failed),
            },
        );
    }

    function sign(fields: SignatureFields) {
        setErrors({});
        router.post(
            url,
            { ...term, ...fields, replaces_existing: replacing },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => {
                    setErrors(failed);

                    if (['tipo', ...Object.keys(required)].some((field) => field in failed)) {
                        setStep('form');
                    }
                },
            },
        );
    }

    if (signedAt !== null && !replacing && step === 'form') {
        return (
            <AgreementPage patient={patient} title={LABEL} back={backToDocuments(patient.id)}>
                <SignedNotice signedAt={signedAt} printUrl={printUrl} onSignNewVersion={() => setReplacing(true)} />
            </AgreementPage>
        );
    }

    return (
        <AgreementPage patient={patient} title={LABEL} back={backToDocuments(patient.id)}>
            {step === 'form' ? (
                <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">Tipo de Termo</p>

                    <fieldset className="space-y-2">
                        <legend className="text-sm font-medium text-zinc-700">Tipo de documento</legend>
                        <div className="flex gap-3">
                            <label className="flex cursor-pointer items-center gap-2">
                                <input
                                    type="radio"
                                    name="tipo"
                                    value="desistencia"
                                    checked={term.tipo === 'desistencia'}
                                    onChange={() => fill('tipo', 'desistencia')}
                                    className="accent-[#C18080]"
                                />
                                <span className="text-sm text-zinc-700">Desistência (com devolução)</span>
                            </label>
                            <label className="flex cursor-pointer items-center gap-2">
                                <input
                                    type="radio"
                                    name="tipo"
                                    value="interrupcao"
                                    checked={term.tipo === 'interrupcao'}
                                    onChange={() => fill('tipo', 'interrupcao')}
                                    className="accent-[#C18080]"
                                />
                                <span className="text-sm text-zinc-700">Interrupção (profissional encerra)</span>
                            </label>
                        </div>
                        <FieldError>{errors.tipo}</FieldError>
                    </fieldset>

                    <div className="space-y-2">
                        <Label htmlFor="tratamento">Tratamento</Label>
                        <Input
                            id="tratamento"
                            value={term.tratamento}
                            onChange={(event) => fill('tratamento', event.target.value)}
                            placeholder="Nome do tratamento em questão"
                            invalid={!!errors.tratamento}
                            className={fieldClasses}
                        />
                        <FieldError>{errors.tratamento}</FieldError>
                    </div>

                    {term.tipo === 'desistencia' && (
                        <div className="grid grid-cols-2 gap-4">
                            <div className="space-y-2">
                                <Label htmlFor="valor_devolucao">Valor a devolver</Label>
                                <Input
                                    id="valor_devolucao"
                                    value={term.valor_devolucao}
                                    onChange={(event) => fill('valor_devolucao', formatMoney(event.target.value))}
                                    placeholder="0,00"
                                    inputMode="numeric"
                                    invalid={!!errors.valor_devolucao}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.valor_devolucao}</FieldError>
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="via_devolucao">Via de devolução</Label>
                                <Input
                                    id="via_devolucao"
                                    value={term.via_devolucao}
                                    onChange={(event) => fill('via_devolucao', event.target.value)}
                                    placeholder="Ex: PIX, transferência..."
                                    invalid={!!errors.via_devolucao}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.via_devolucao}</FieldError>
                            </div>
                        </div>
                    )}

                    <button
                        type="button"
                        onClick={proceed}
                        className="w-full rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95"
                    >
                        Continuar para assinatura
                    </button>

                    <PreparedLink
                        patient={patient}
                        documentType="desistencia-interrupcao"
                        label="Termo de Desistência / Interrupção"
                        draft={draft}
                        changed={changed}
                        processing={processing}
                        error={errors.patient_identity}
                        onGenerate={generateLink}
                    />
                </div>
            ) : (
                <>
                    <AgreementPreview html={preview} refreshing={refreshing} />

                    <InClinicSignature
                        patientName={patient.name}
                        signing={signing}
                        errors={errors}
                        processing={processing}
                        onSign={sign}
                    />

                    <button
                        type="button"
                        onClick={() => setStep('form')}
                        className="flex cursor-pointer items-center gap-1 text-sm text-zinc-400 transition-colors hover:text-zinc-600"
                    >
                        <ChevronLeft aria-hidden="true" className="size-4" />
                        Voltar ao formulário
                    </button>
                </>
            )}
        </AgreementPage>
    );
}

function backToDocuments(patientId: number) {
    return { href: `/patients/${patientId}/agreements`, label: 'Voltar aos documentos' };
}

function termOf(draft: PreparedDraft | null): Term {
    const text = (field: keyof Term) => {
        const value = draft?.formData?.[field];

        return typeof value === 'string' ? value : '';
    };

    return {
        tipo: text('tipo') === 'interrupcao' ? 'interrupcao' : 'desistencia',
        tratamento: text('tratamento'),
        valor_devolucao: text('valor_devolucao'),
        via_devolucao: text('via_devolucao'),
    };
}
