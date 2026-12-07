import { router } from '@inertiajs/react';
import { LoaderCircle } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import {
    type AnamneseAnswers,
    AnamneseQuestionnaire,
    MANDATORY,
    QuestionErrors,
    submittedAnswers,
} from '@/components/agreements/anamnese-questionnaire';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';

interface Props {
    patient: { id: number; name: string };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    /** The answers on record, or a blank questionnaire. */
    answers: AnamneseAnswers;
    diseases: string[];
    preview: string;
    signing: SigningProps;
}

/**
 * The Livewire `patients.agreements.anamnese` page: the health questionnaire
 * first, then the document as it will be printed and the signature.
 */
export default function Anamnese({
    patient,
    signedAt,
    printUrl,
    answers: onRecord,
    diseases,
    preview,
    signing,
}: Props) {
    const [replacing, setReplacing] = useState(false);
    const [signingStep, setSigningStep] = useState(false);
    const [answers, setAnswers] = useState<AnamneseAnswers>(onRecord);
    const [refreshing, setRefreshing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    function answer<K extends keyof AnamneseAnswers>(field: K, value: AnamneseAnswers[K]) {
        setAnswers((current) => ({ ...current, [field]: value }));
    }

    function proceed() {
        const missing = Object.fromEntries(
            MANDATORY.filter(([field]) =>
                field === 'queixa_principal' ? answers.queixa_principal.trim() === '' : answers[field] === null,
            ).map(([field, label]) => [field, `Responda: ${label.replace(/^\d+\) /, '')}`]),
        );

        setErrors(missing);

        if (Object.keys(missing).length > 0) {
            return;
        }

        router.reload({
            only: ['preview'],
            data: submittedAnswers(answers, diseases),
            onStart: () => setRefreshing(true),
            onFinish: () => setRefreshing(false),
            onSuccess: () => setSigningStep(true),
        });
    }

    function sign(fields: SignatureFields) {
        setErrors({});
        router.post(
            `/patients/${patient.id}/agreements/anamnese`,
            {
                ...answers,
                doencas: diseases.filter((name) => answers.doencas[name]),
                ...fields,
                replaces_existing: replacing,
            },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => {
                    setErrors(failed);

                    if (MANDATORY.some(([field]) => failed[field])) {
                        setSigningStep(false);
                    }
                },
            },
        );
    }

    return (
        <AgreementPage patient={patient} title="Questionário de Saúde — Anamnese">
            {signedAt !== null && !replacing ? (
                <SignedNotice signedAt={signedAt} printUrl={printUrl} onSignNewVersion={() => setReplacing(true)} />
            ) : !signingStep ? (
                <>
                    <AnamneseQuestionnaire
                        answers={answers}
                        diseases={diseases}
                        errors={errors}
                        onAnswer={answer}
                        label="Questionário de Saúde"
                    />

                    <QuestionErrors errors={errors} />

                    <button
                        type="button"
                        onClick={proceed}
                        disabled={refreshing}
                        className="flex w-full items-center justify-center gap-2 rounded-2xl bg-[#C18080] py-3 text-sm font-medium text-white transition-all active:scale-95"
                    >
                        {refreshing && <LoaderCircle aria-hidden="true" className="size-4 animate-spin" />}
                        <span>Continuar para Assinatura</span>
                    </button>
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
                        onClick={() => setSigningStep(false)}
                        className="w-full rounded-2xl bg-zinc-100 py-2.5 text-sm font-medium text-zinc-500 transition-all active:scale-95"
                    >
                        Voltar ao formulário
                    </button>
                </>
            )}
        </AgreementPage>
    );
}
