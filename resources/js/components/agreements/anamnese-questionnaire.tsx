import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

export type YesNo = boolean | null;

export interface AnamneseAnswers {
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

export type Question = {
    [K in keyof AnamneseAnswers]: AnamneseAnswers[K] extends YesNo ? K : never;
}[keyof AnamneseAnswers];
type Text = {
    [K in keyof AnamneseAnswers]: AnamneseAnswers[K] extends string ? K : never;
}[keyof AnamneseAnswers];

/** The questions that must be answered before the signature, as the form names them. */
export const MANDATORY: [Question | 'queixa_principal', string][] = [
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

/** A blank questionnaire, with every disease of question 11 unticked. */
export function blankAnswers(diseases: string[]): AnamneseAnswers {
    return {
        queixa_principal: '',
        em_tratamento_medico: null,
        bom_estado_saude: null,
        usa_medicamento: null,
        qual_medicamento: '',
        tomou_anestesico: null,
        reacao_anestesico: null,
        tem_alergia: null,
        qual_alergia: '',
        remedio_temperatura_crianca: null,
        qual_remedio: '',
        sangra_muito: null,
        dor_no_peito: null,
        fez_cirurgia: null,
        usa_marcapasso: null,
        sinusite: null,
        doencas: Object.fromEntries(diseases.map((name) => [name, false])),
        doenca_familia: '',
        dor_cabeca_mandibula: null,
        dificuldade_abrir_boca: null,
        gravida_amamentando: null,
        info_adicional_saude: '',
        equipamento_especial: '',
        exames_complementares: null,
    };
}

/** The answers as the server takes them: the ticked diseases by name, unanswered questions left out. */
export function submittedAnswers(answers: AnamneseAnswers, diseases: string[]) {
    return Object.fromEntries(
        Object.entries({ ...answers, doencas: diseases.filter((name) => answers.doencas[name]) }).filter(
            ([, value]) => value !== null,
        ),
    );
}

const textClasses =
    'w-full rounded-xl border border-zinc-200 bg-zinc-50 px-3 py-2 text-sm text-zinc-700 focus:ring-1 focus:ring-[#C18080] focus:outline-none';

/**
 * The Livewire health questionnaire, shared by the clinic's form and the
 * public link: seventeen questions, the follow-ups shown as they apply.
 */
export function AnamneseQuestionnaire({
    answers,
    diseases,
    errors,
    onAnswer,
    label,
    children,
}: {
    answers: AnamneseAnswers;
    diseases: string[];
    errors: Partial<Record<string, string>>;
    onAnswer: <K extends keyof AnamneseAnswers>(field: K, value: AnamneseAnswers[K]) => void;
    /** The small uppercase label over the questions. */
    label: string;
    /** Anything shown above the label, such as a heading. */
    children?: ReactNode;
}) {
    function followUp(field: Text, placeholder: string) {
        return (
            <TextInput value={answers[field]} placeholder={placeholder} onChange={(value) => onAnswer(field, value)} />
        );
    }

    return (
        <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            {children}

            <div className="space-y-5">
                <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">{label}</p>

                <div className="space-y-2">
                    <div className="flex items-start justify-between gap-3">
                        <label htmlFor="queixa_principal" className="flex-1 text-sm text-zinc-700">
                            1) Queixa principal
                        </label>
                        <YesNoAside
                            label="Sob tratamento médico?"
                            value={answers.em_tratamento_medico}
                            onChange={(value) => onAnswer('em_tratamento_medico', value)}
                        />
                    </div>
                    <TextInput
                        id="queixa_principal"
                        value={answers.queixa_principal}
                        placeholder="Descreva a queixa principal..."
                        onChange={(value) => onAnswer('queixa_principal', value)}
                    />
                    <FieldMessage>{errors.queixa_principal}</FieldMessage>
                    <FieldMessage>{errors.em_tratamento_medico}</FieldMessage>
                </div>

                <YesNoRow
                    label="2) Você está em bom estado de saúde?"
                    value={answers.bom_estado_saude}
                    onChange={(value) => onAnswer('bom_estado_saude', value)}
                    error={errors.bom_estado_saude}
                />

                <div className="space-y-2">
                    <YesNoRow
                        label="3) Faz uso de medicamento?"
                        value={answers.usa_medicamento}
                        onChange={(value) => onAnswer('usa_medicamento', value)}
                        error={errors.usa_medicamento}
                    />
                    {answers.usa_medicamento && followUp('qual_medicamento', 'Qual medicamento?')}
                </div>

                <div className="space-y-1">
                    <YesNoRow
                        label="4) Já tomou anestésico?"
                        value={answers.tomou_anestesico}
                        onChange={(value) => onAnswer('tomou_anestesico', value)}
                        error={errors.tomou_anestesico}
                    />
                    {answers.tomou_anestesico && (
                        <YesNoRow
                            label="Teve reação inesperada?"
                            value={answers.reacao_anestesico}
                            onChange={(value) => onAnswer('reacao_anestesico', value)}
                            indent
                        />
                    )}
                </div>

                <div className="space-y-2">
                    <YesNoRow
                        label="5) Tem algum tipo de alergia?"
                        value={answers.tem_alergia}
                        onChange={(value) => onAnswer('tem_alergia', value)}
                        error={errors.tem_alergia}
                    />
                    {answers.tem_alergia && followUp('qual_alergia', 'Qual alergia?')}
                </div>

                <div className="space-y-2">
                    <YesNoRow
                        label="6) Já tomou remédio que provocou reação inesperada?"
                        value={answers.remedio_temperatura_crianca}
                        onChange={(value) => onAnswer('remedio_temperatura_crianca', value)}
                    />
                    {answers.remedio_temperatura_crianca && followUp('qual_remedio', 'Qual remédio?')}
                </div>

                <YesNoRow
                    label="7) Sangra muito quando se corta ou extrai dente?"
                    value={answers.sangra_muito}
                    onChange={(value) => onAnswer('sangra_muito', value)}
                    error={errors.sangra_muito}
                />

                <div className="flex items-center gap-6">
                    <YesNoInline
                        label="8) Sente dor no peito logo após esforço?"
                        value={answers.dor_no_peito}
                        onChange={(value) => onAnswer('dor_no_peito', value)}
                        error={errors.dor_no_peito}
                    />
                    <YesNoInline
                        label="Já fez alguma cirurgia?"
                        value={answers.fez_cirurgia}
                        onChange={(value) => onAnswer('fez_cirurgia', value)}
                        error={errors.fez_cirurgia}
                    />
                </div>

                <YesNoRow
                    label="9) Faz uso de marcapasso ou válvula cardíaca?"
                    value={answers.usa_marcapasso}
                    onChange={(value) => onAnswer('usa_marcapasso', value)}
                    error={errors.usa_marcapasso}
                />
                <YesNoRow
                    label="10) Já teve ou tem sinusite?"
                    value={answers.sinusite}
                    onChange={(value) => onAnswer('sinusite', value)}
                    error={errors.sinusite}
                />

                <div className="space-y-3">
                    <p className="text-sm text-zinc-700">11) Tem algumas dessas doenças?</p>
                    <div className="grid grid-cols-2 gap-2">
                        {diseases.map((name) => (
                            <label key={name} className="flex cursor-pointer items-center gap-2 text-sm text-zinc-600">
                                <input
                                    type="checkbox"
                                    checked={answers.doencas[name] ?? false}
                                    onChange={(event) =>
                                        onAnswer('doencas', { ...answers.doencas, [name]: event.target.checked })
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
                    onChange={(value) => onAnswer('dor_cabeca_mandibula', value)}
                    error={errors.dor_cabeca_mandibula}
                />
                <YesNoRow
                    label="13) Dificuldade ou barulho ao abrir a boca?"
                    value={answers.dificuldade_abrir_boca}
                    onChange={(value) => onAnswer('dificuldade_abrir_boca', value)}
                    error={errors.dificuldade_abrir_boca}
                />
                <YesNoRow
                    label="14) Grávida ou amamentando?"
                    value={answers.gravida_amamentando}
                    onChange={(value) => onAnswer('gravida_amamentando', value)}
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
                        onChange={(event) => onAnswer('info_adicional_saude', event.target.value)}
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
                        onChange={(value) => onAnswer('equipamento_especial', value)}
                    />
                </div>

                <YesNoRow
                    label="17) Exames complementares?"
                    value={answers.exames_complementares}
                    onChange={(value) => onAnswer('exames_complementares', value)}
                    error={errors.exames_complementares}
                />
            </div>
        </div>
    );
}

/** Every unanswered mandatory question, listed under the form. */
export function QuestionErrors({ errors }: { errors: Partial<Record<string, string>> }) {
    const messages = MANDATORY.map(([field]) => errors[field]).filter((error) => error !== undefined);

    if (messages.length === 0) {
        return null;
    }

    return (
        <div className="rounded-2xl border border-red-100 bg-red-50 p-4">
            <p className="mb-1 text-sm font-medium text-red-700">
                Por favor, responda todas as perguntas obrigatórias:
            </p>
            <ul className="list-inside list-disc space-y-0.5 text-xs text-red-600">
                {messages.map((error) => (
                    <li key={error}>{error}</li>
                ))}
            </ul>
        </div>
    );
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
