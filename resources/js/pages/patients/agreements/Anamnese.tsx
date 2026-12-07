import { router } from '@inertiajs/react';
import { LoaderCircle } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';
import { cn } from '@/lib/utils';

type YesNo = boolean | null;

interface Answers {
    queixa_principal: string;
    em_tratamento_medico: YesNo;
    bom_estado_saude: YesNo;
    usa_medicamento: YesNo;
    qual_medicamento: string;
    tomou_anestesico: YesNo;
    reacao_anestesico: YesNo;
    tem_alergia: YesNo;
    qual_alergia: string;
    remedio_temperatura_crianca: YesNo;
    qual_remedio: string;
    sangra_muito: YesNo;
    dor_no_peito: YesNo;
    fez_cirurgia: YesNo;
    usa_marcapasso: YesNo;
    sinusite: YesNo;
    doencas: Record<string, boolean>;
    doenca_familia: string;
    dor_cabeca_mandibula: YesNo;
    dificuldade_abrir_boca: YesNo;
    gravida_amamentando: YesNo;
    info_adicional_saude: string;
    equipamento_especial: string;
    exames_complementares: YesNo;
}

type Question = {
    [K in keyof Answers]: Answers[K] extends YesNo ? K : never;
}[keyof Answers];
type Text = {
    [K in keyof Answers]: Answers[K] extends string ? K : never;
}[keyof Answers];

interface Props {
    patient: { id: number; name: string };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    /** The answers on record, or a blank questionnaire. */
    answers: Answers;
    diseases: string[];
    preview: string;
    signing: SigningProps;
}

/** The questions that must be answered before the signature, as the form names them. */
const MANDATORY: [Question | 'queixa_principal', string][] = [
    ['queixa_principal', '1) Queixa principal'],
    ['em_tratamento_medico', 'Sob tratamento médico?'],
    ['bom_estado_saude', '2) Você está em bom estado de saúde?'],
    ['usa_medicamento', '3) Faz uso de medicamento?'],
    ['tomou_anestesico', '4) Já tomou anestésico?'],
    ['tem_alergia', '5) Tem algum tipo de alergia?'],
    ['sangra_muito', '7) Sangra muito quando se corta ou extrai dente?'],
    ['dor_no_peito', '8) Sente dor no peito logo após esforço?'],
    ['fez_cirurgia', 'Já fez alguma cirurgia?'],
    ['usa_marcapasso', '9) Faz uso de marcapasso ou válvula cardíaca?'],
    ['sinusite', '10) Já teve ou tem sinusite?'],
    ['dor_cabeca_mandibula', '12) Sente dor de cabeça, mandíbula, ouvido ou na face?'],
    ['dificuldade_abrir_boca', '13) Dificuldade ou barulho ao abrir a boca?'],
    ['gravida_amamentando', '14) Grávida ou amamentando?'],
    ['exames_complementares', '17) Exames complementares?'],
];

const textClasses =
    'w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm text-zinc-700 focus:ring-1 focus:ring-[#C18080] focus:outline-none';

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
    const [answers, setAnswers] = useState<Answers>(onRecord);
    const [refreshing, setRefreshing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    function answer<K extends keyof Answers>(field: K, value: Answers[K]) {
        setAnswers((current) => ({ ...current, [field]: value }));
    }

    function chosenDiseases() {
        return diseases.filter((name) => answers.doencas[name]);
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

        const data = Object.fromEntries(
            Object.entries({ ...answers, doencas: chosenDiseases() }).filter(([, value]) => value !== null),
        );

        router.reload({
            only: ['preview'],
            data,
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
                doencas: chosenDiseases(),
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

    const questionErrors = MANDATORY.map(([field]) => errors[field]).filter((error) => error !== undefined);

    return (
        <AgreementPage patient={patient} title="Questionário de Saúde — Anamnese">
            {signedAt !== null && !replacing ? (
                <SignedNotice signedAt={signedAt} printUrl={printUrl} onSignNewVersion={() => setReplacing(true)} />
            ) : !signingStep ? (
                <>
                    <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                            Questionário de Saúde
                        </p>

                        <div className="space-y-2">
                            <div className="flex items-start justify-between gap-3">
                                <label htmlFor="queixa_principal" className="flex-1 text-sm text-zinc-700">
                                    1) Queixa principal
                                </label>
                                <YesNoAside
                                    label="Sob tratamento médico?"
                                    value={answers.em_tratamento_medico}
                                    onChange={(value) => answer('em_tratamento_medico', value)}
                                />
                            </div>
                            <TextInput
                                id="queixa_principal"
                                value={answers.queixa_principal}
                                placeholder="Descreva a queixa principal..."
                                onChange={(value) => answer('queixa_principal', value)}
                            />
                            <FieldMessage>{errors.queixa_principal}</FieldMessage>
                            <FieldMessage>{errors.em_tratamento_medico}</FieldMessage>
                        </div>

                        <YesNoRow
                            label="2) Você está em bom estado de saúde?"
                            value={answers.bom_estado_saude}
                            onChange={(value) => answer('bom_estado_saude', value)}
                            error={errors.bom_estado_saude}
                        />

                        <div className="space-y-2">
                            <YesNoRow
                                label="3) Faz uso de medicamento?"
                                value={answers.usa_medicamento}
                                onChange={(value) => answer('usa_medicamento', value)}
                                error={errors.usa_medicamento}
                            />
                            {answers.usa_medicamento && followUp('qual_medicamento', 'Qual medicamento?')}
                        </div>

                        <div className="space-y-1">
                            <YesNoRow
                                label="4) Já tomou anestésico?"
                                value={answers.tomou_anestesico}
                                onChange={(value) => answer('tomou_anestesico', value)}
                                error={errors.tomou_anestesico}
                            />
                            {answers.tomou_anestesico && (
                                <YesNoRow
                                    label="Teve reação inesperada?"
                                    value={answers.reacao_anestesico}
                                    onChange={(value) => answer('reacao_anestesico', value)}
                                    indent
                                />
                            )}
                        </div>

                        <div className="space-y-2">
                            <YesNoRow
                                label="5) Tem algum tipo de alergia?"
                                value={answers.tem_alergia}
                                onChange={(value) => answer('tem_alergia', value)}
                                error={errors.tem_alergia}
                            />
                            {answers.tem_alergia && followUp('qual_alergia', 'Qual alergia?')}
                        </div>

                        <div className="space-y-2">
                            <YesNoRow
                                label="6) Já tomou remédio que provocou reação inesperada?"
                                value={answers.remedio_temperatura_crianca}
                                onChange={(value) => answer('remedio_temperatura_crianca', value)}
                            />
                            {answers.remedio_temperatura_crianca && followUp('qual_remedio', 'Qual remédio?')}
                        </div>

                        <YesNoRow
                            label="7) Sangra muito quando se corta ou extrai dente?"
                            value={answers.sangra_muito}
                            onChange={(value) => answer('sangra_muito', value)}
                            error={errors.sangra_muito}
                        />

                        <div className="flex items-center gap-6">
                            <YesNoInline
                                label="8) Sente dor no peito logo após esforço?"
                                value={answers.dor_no_peito}
                                onChange={(value) => answer('dor_no_peito', value)}
                                error={errors.dor_no_peito}
                            />
                            <YesNoInline
                                label="Já fez alguma cirurgia?"
                                value={answers.fez_cirurgia}
                                onChange={(value) => answer('fez_cirurgia', value)}
                                error={errors.fez_cirurgia}
                            />
                        </div>

                        <YesNoRow
                            label="9) Faz uso de marcapasso ou válvula cardíaca?"
                            value={answers.usa_marcapasso}
                            onChange={(value) => answer('usa_marcapasso', value)}
                            error={errors.usa_marcapasso}
                        />
                        <YesNoRow
                            label="10) Já teve ou tem sinusite?"
                            value={answers.sinusite}
                            onChange={(value) => answer('sinusite', value)}
                            error={errors.sinusite}
                        />

                        <div className="space-y-3">
                            <p className="text-sm text-zinc-700">11) Tem algumas dessas doenças?</p>
                            <div className="grid grid-cols-2 gap-2">
                                {diseases.map((name) => (
                                    <label
                                        key={name}
                                        className="flex cursor-pointer items-center gap-2 text-sm text-zinc-600"
                                    >
                                        <input
                                            type="checkbox"
                                            checked={answers.doencas[name] ?? false}
                                            onChange={(event) =>
                                                answer('doencas', {
                                                    ...answers.doencas,
                                                    [name]: event.target.checked,
                                                })
                                            }
                                            className="rounded border-zinc-300 text-[#C18080] focus:ring-[#C18080]"
                                        />
                                        {name}
                                    </label>
                                ))}
                            </div>
                            {followUp('doenca_familia', 'Alguma doença frequente na família?')}
                        </div>

                        <YesNoRow
                            label="12) Sente dor de cabeça, mandíbula, ouvido ou na face?"
                            value={answers.dor_cabeca_mandibula}
                            onChange={(value) => answer('dor_cabeca_mandibula', value)}
                            error={errors.dor_cabeca_mandibula}
                        />
                        <YesNoRow
                            label="13) Dificuldade ou barulho ao abrir a boca?"
                            value={answers.dificuldade_abrir_boca}
                            onChange={(value) => answer('dificuldade_abrir_boca', value)}
                            error={errors.dificuldade_abrir_boca}
                        />
                        <YesNoRow
                            label="14) Grávida ou amamentando?"
                            value={answers.gravida_amamentando}
                            onChange={(value) => answer('gravida_amamentando', value)}
                            error={errors.gravida_amamentando}
                        />

                        <div className="space-y-2">
                            <label htmlFor="info_adicional_saude" className="text-sm text-zinc-700">
                                15) Há alguma outra informação importante sobre sua saúde?
                            </label>
                            <textarea
                                id="info_adicional_saude"
                                rows={2}
                                value={answers.info_adicional_saude}
                                placeholder="Informações adicionais..."
                                onChange={(event) => answer('info_adicional_saude', event.target.value)}
                                className={cn(textClasses, 'resize-none')}
                            />
                        </div>

                        <div className="space-y-2">
                            <label htmlFor="equipamento_especial" className="text-sm text-zinc-700">
                                16) Equipamento especial?
                            </label>
                            <TextInput
                                id="equipamento_especial"
                                value={answers.equipamento_especial}
                                placeholder="Descreva se houver..."
                                onChange={(value) => answer('equipamento_especial', value)}
                            />
                        </div>

                        <YesNoRow
                            label="17) Exames complementares?"
                            value={answers.exames_complementares}
                            onChange={(value) => answer('exames_complementares', value)}
                            error={errors.exames_complementares}
                        />
                    </div>

                    {questionErrors.length > 0 && (
                        <div className="rounded-2xl border border-red-100 bg-red-50 p-4">
                            <p className="mb-1 text-sm font-medium text-red-700">
                                Por favor, responda todas as perguntas obrigatórias:
                            </p>
                            <ul className="list-inside list-disc space-y-0.5 text-xs text-red-600">
                                {questionErrors.map((error) => (
                                    <li key={error}>{error}</li>
                                ))}
                            </ul>
                        </div>
                    )}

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

    function followUp(field: Text, placeholder: string) {
        return (
            <TextInput value={answers[field]} placeholder={placeholder} onChange={(value) => answer(field, value)} />
        );
    }
}

function TextInput({
    id,
    value,
    placeholder,
    onChange,
}: {
    id?: string;
    value: string;
    placeholder: string;
    onChange: (value: string) => void;
}) {
    return (
        <input
            id={id}
            type="text"
            value={value}
            placeholder={placeholder}
            onChange={(event) => onChange(event.target.value)}
            className={textClasses}
        />
    );
}

function FieldMessage({ children, indent = false }: { children?: string; indent?: boolean }) {
    return children ? <p className={cn('text-xs text-red-500', indent && 'pl-4')}>{children}</p> : null;
}

interface YesNoProps {
    label: string;
    value: YesNo;
    onChange: (value: boolean) => void;
    error?: string;
}

function YesNoButtons({
    value,
    onChange,
    size,
    hover = false,
}: Pick<YesNoProps, 'value' | 'onChange'> & { size: string; hover?: boolean }) {
    return (
        <>
            <button
                type="button"
                aria-pressed={value === true}
                onClick={() => onChange(true)}
                className={cn(
                    'rounded-full border text-xs font-medium transition-all',
                    size,
                    value === true
                        ? 'border-[#C18080] bg-[#C18080] text-white'
                        : cn('border-zinc-200 bg-white text-zinc-500', hover && 'hover:border-[#C18080]'),
                )}
            >
                Sim
            </button>
            <button
                type="button"
                aria-pressed={value === false}
                onClick={() => onChange(false)}
                className={cn(
                    'rounded-full border text-xs font-medium transition-all',
                    size,
                    value === false
                        ? 'border-zinc-700 bg-zinc-700 text-white'
                        : cn('border-zinc-200 bg-white text-zinc-500', hover && 'hover:border-zinc-400'),
                )}
            >
                Não
            </button>
        </>
    );
}

/** A full-width yes/no row. */
function YesNoRow({ label, value, onChange, error, indent = false }: YesNoProps & { indent?: boolean }) {
    return (
        <>
            <div className={cn('flex items-center justify-between gap-3', indent && 'pl-4')}>
                <span className="flex-1 text-sm text-zinc-700">{label}</span>
                <div className="flex shrink-0 items-center gap-2">
                    <YesNoButtons value={value} onChange={onChange} size="px-3 py-1" hover />
                </div>
            </div>
            <FieldMessage indent={indent}>{error}</FieldMessage>
        </>
    );
}

/** A compact yes/no, used side by side. */
function YesNoInline({ label, value, onChange, error }: YesNoProps) {
    return (
        <div className="flex-1 space-y-1.5">
            <span className="text-sm text-zinc-700">{label}</span>
            <div className="flex items-center gap-2">
                <YesNoButtons value={value} onChange={onChange} size="px-3 py-1" />
            </div>
            <FieldMessage>{error}</FieldMessage>
        </div>
    );
}

/** A right-aligned yes/no beside another field. */
function YesNoAside({ label, value, onChange }: Omit<YesNoProps, 'error'>) {
    return (
        <div className="shrink-0 space-y-1 text-right">
            <span className="text-xs text-zinc-400">{label}</span>
            <div className="flex items-center gap-1.5">
                <YesNoButtons value={value} onChange={onChange} size="px-2.5 py-0.5" />
            </div>
        </div>
    );
}
