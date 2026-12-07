import { router } from '@inertiajs/react';
import { ChevronLeft } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import { ContractIdentity } from '@/components/agreements/contract-identity';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';
import { type PreparedDraft, PreparedLink } from '@/components/agreements/prepared-link';
import { FieldError, Input, Label, Textarea } from '@/components/form';
import type { IdentityValues } from '@/components/patient-identity-fields';
import { formatMoney } from '@/lib/masks';

interface Props {
    patient: { id: number; name: string; phone: string | null };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    hasContractData: boolean;
    identity: IdentityValues;
    draft: PreparedDraft | null;
    preview: string;
    signing: SigningProps;
}

interface Figures {
    procedimentos: string;
    num_sessoes: string;
    valor_total: string;
    forma_pagamento: string;
}

const LABEL = 'Contrato de Prestação de Serviços';

const required: Record<keyof Figures, string> = {
    procedimentos: 'Informe os procedimentos contratados.',
    num_sessoes: 'Informe o número de sessões.',
    valor_total: 'Informe o valor total.',
    forma_pagamento: 'Informe a forma de pagamento.',
};

const fieldClasses = 'rounded-xl border-zinc-200 bg-zinc-50 text-sm focus:ring-1 focus:ring-[#C18080]';

/**
 * The Livewire `patients.agreements.contrato-servicos` page. The clinic
 * states the figures, then either takes the signature at the counter or
 * saves the contract and sends the patient a link to sign it at home.
 */
export default function ServiceContract({
    patient,
    signedAt,
    printUrl,
    hasContractData,
    identity,
    draft,
    preview,
    signing,
}: Props) {
    const [step, setStep] = useState<'form' | 'signing'>('form');
    const [replacing, setReplacing] = useState(false);
    const [figures, setFigures] = useState<Figures>(() => figuresOf(draft));
    const [refreshing, setRefreshing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    const url = `/patients/${patient.id}/agreements/contrato-servicos`;
    const saved = draft === null ? null : figuresOf(draft);
    const changed =
        saved === null || (Object.keys(figures) as (keyof Figures)[]).some((field) => figures[field] !== saved[field]);

    function fill(field: keyof Figures, value: string) {
        setFigures((current) => ({ ...current, [field]: value }));
    }

    function missing(): Record<string, string> {
        return Object.fromEntries(
            (Object.keys(required) as (keyof Figures)[])
                .filter((field) => figures[field].trim() === '')
                .map((field) => [field, required[field]]),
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
            data: { ...figures },
            onStart: () => setRefreshing(true),
            onFinish: () => setRefreshing(false),
        });
    }

    function generateLink() {
        setErrors({});
        router.post(
            `${url}/draft`,
            { ...figures },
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
            { ...figures, ...fields, replaces_existing: replacing },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => {
                    setErrors(failed);

                    if (['patient_identity', ...Object.keys(required)].some((field) => field in failed)) {
                        setStep('form');
                    }
                },
            },
        );
    }

    if (signedAt !== null && !replacing && step === 'form') {
        return (
            <AgreementPage patient={patient} title={LABEL} back={backToDocuments(patient.id)}>
                <SignedNotice
                    heading="Contrato assinado"
                    signedAt={signedAt}
                    printUrl={printUrl}
                    onSignNewVersion={() => setReplacing(true)}
                />
            </AgreementPage>
        );
    }

    return (
        <AgreementPage patient={patient} title={LABEL} back={backToDocuments(patient.id)}>
            {step === 'form' ? (
                <>
                    {!hasContractData && (
                        <ContractIdentity url={`${url}/identity`} identity={identity} error={errors.patient_identity} />
                    )}

                    <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                            Dados do Contrato
                        </p>

                        <div className="space-y-2">
                            <Label htmlFor="procedimentos">Procedimentos contratados</Label>
                            <Textarea
                                id="procedimentos"
                                rows={3}
                                value={figures.procedimentos}
                                onChange={(event) => fill('procedimentos', event.target.value)}
                                placeholder="Descreva os procedimentos incluídos no contrato..."
                                invalid={!!errors.procedimentos}
                                className={`resize-none ${fieldClasses}`}
                            />
                            <FieldError>{errors.procedimentos}</FieldError>
                        </div>

                        <div className="grid grid-cols-2 gap-4">
                            <div className="space-y-2">
                                <Label htmlFor="num_sessoes">Número de sessões</Label>
                                <Input
                                    id="num_sessoes"
                                    value={figures.num_sessoes}
                                    onChange={(event) => fill('num_sessoes', event.target.value)}
                                    placeholder="Ex: 6 sessões"
                                    invalid={!!errors.num_sessoes}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.num_sessoes}</FieldError>
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="valor_total">Valor total</Label>
                                <Input
                                    id="valor_total"
                                    value={figures.valor_total}
                                    onChange={(event) => fill('valor_total', formatMoney(event.target.value))}
                                    placeholder="0,00"
                                    inputMode="numeric"
                                    invalid={!!errors.valor_total}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.valor_total}</FieldError>
                            </div>
                        </div>

                        <div className="space-y-2">
                            <Label htmlFor="forma_pagamento">Forma de pagamento</Label>
                            <Input
                                id="forma_pagamento"
                                value={figures.forma_pagamento}
                                onChange={(event) => fill('forma_pagamento', event.target.value)}
                                placeholder="Ex: 3x no cartão de crédito"
                                invalid={!!errors.forma_pagamento}
                                className={fieldClasses}
                            />
                            <FieldError>{errors.forma_pagamento}</FieldError>
                        </div>

                        <button
                            type="button"
                            onClick={proceed}
                            disabled={!hasContractData}
                            className="w-full rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95 disabled:opacity-60 disabled:hover:bg-[#C18080] disabled:active:scale-100"
                        >
                            Continuar para assinatura
                        </button>

                        {!hasContractData && (
                            <p className="text-center text-xs text-amber-600">
                                Preencha os dados do paciente acima para liberar a assinatura.
                            </p>
                        )}

                        <PreparedLink
                            patient={patient}
                            documentType="contrato-prestacao-servicos"
                            label={LABEL}
                            draft={draft}
                            changed={changed}
                            processing={processing}
                            error={hasContractData ? errors.patient_identity : undefined}
                            onGenerate={generateLink}
                        />
                    </div>
                </>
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

function figuresOf(draft: PreparedDraft | null): Figures {
    const text = (field: keyof Figures) => {
        const value = draft?.formData?.[field];

        return typeof value === 'string' ? value : '';
    };

    return {
        procedimentos: text('procedimentos'),
        num_sessoes: text('num_sessoes'),
        valor_total: text('valor_total'),
        forma_pagamento: text('forma_pagamento'),
    };
}
