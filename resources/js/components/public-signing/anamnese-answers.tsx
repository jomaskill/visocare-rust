import { router } from '@inertiajs/react';
import { ClipboardList, LoaderCircle } from 'lucide-react';
import { useState } from 'react';

import {
    type AnamneseAnswers,
    AnamneseQuestionnaire,
    blankAnswers,
    QuestionErrors,
    submittedAnswers,
} from '@/components/agreements/anamnese-questionnaire';

import { StepHeader } from './status-card';

/**
 * The health questionnaire on the public link, answered by the patient on
 * their own device. Answers already given come back when they return to it
 * from the signature.
 */
export function AnamneseAnswersStep({
    action,
    diseases,
    initial,
    onAnswered,
}: {
    action: string;
    diseases: string[];
    initial: AnamneseAnswers | null;
    onAnswered?: () => void;
}) {
    const [answers, setAnswers] = useState<AnamneseAnswers>(initial ?? blankAnswers(diseases));
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});

    function answer<K extends keyof AnamneseAnswers>(field: K, value: AnamneseAnswers[K]) {
        setAnswers((current) => ({ ...current, [field]: value }));
    }

    function proceed() {
        router.post(action, submittedAnswers(answers, diseases), {
            preserveScroll: true,
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: setErrors,
            onSuccess: () => {
                setErrors({});
                onAnswered?.();
            },
        });
    }

    return (
        <>
            <AnamneseQuestionnaire
                answers={answers}
                diseases={diseases}
                errors={errors}
                onAnswer={answer}
                label="Anamnese"
            >
                <div className="mb-5">
                    <StepHeader
                        icon={ClipboardList}
                        title="Questionário de Saúde"
                        subtitle="Responda com sinceridade — suas respostas são confidenciais"
                    />
                </div>
            </AnamneseQuestionnaire>

            <QuestionErrors errors={errors} />

            <button
                type="button"
                onClick={proceed}
                disabled={processing}
                className="flex w-full items-center justify-center gap-2 rounded-2xl bg-[#C18080] py-3 text-sm font-medium text-white transition-all active:scale-95"
            >
                {processing && <LoaderCircle aria-hidden="true" className="size-4 animate-spin" />}
                <span>Continuar para Assinatura</span>
            </button>
        </>
    );
}
