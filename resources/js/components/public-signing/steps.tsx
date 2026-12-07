import { useForm } from '@inertiajs/react';
import { IdCard, PenLine, Users } from 'lucide-react';
import { useState } from 'react';

import { AgreementPreview } from '@/components/agreements/agreement-page';
import { Field, FieldError, Input, Label, Select } from '@/components/form';
import { SignaturePad } from '@/components/signature-pad';
import { formatCep, formatCpf } from '@/lib/masks';

import { ContinueButton, PrivacyNotice, StepHeader } from './status-card';

export interface Identity {
    mode: 'challenge' | 'mixed' | 'declare';
    challenged: ('cpf' | 'birth_date')[];
    declaresContractData: boolean;
    declaresBirthDate: boolean;
}

export interface Professional {
    name: string;
    registration: string | null;
}

interface Choice {
    value: string;
    label: string;
}

const ufs = 'AC AL AP AM BA CE DF ES GO MA MT MS MG PA PB PR PE PI RJ RN RS RO RR SC SP SE TO'.split(' ');

/**
 * Who is signing. What the clinic holds is proved, never restated; what it
 * does not hold is stated, and the evidence records which was which.
 */
export function IdentityStep({
    action,
    identity,
    professional,
}: {
    action: string;
    identity: Identity;
    professional: Professional;
}) {
    const challengesCpf = identity.challenged.includes('cpf');
    const challengesBirthDate = identity.challenged.includes('birth_date');

    const { data, setData, post, processing, errors } = useForm({
        challenge_cpf: '',
        challenge_birth_date: '',
        patient_cpf: '',
        patient_birth_date: '',
        cep: '',
        logradouro: '',
        numero: '',
        complemento: '',
        bairro: '',
        cidade: '',
        uf: '',
    });

    function text(
        field: 'logradouro' | 'numero' | 'complemento' | 'bairro' | 'cidade',
        label: string,
        placeholder: string,
    ) {
        return (
            <Field className={field === 'logradouro' ? 'sm:col-span-2' : undefined}>
                <Label htmlFor={field}>{label}</Label>
                <Input
                    id={field}
                    value={data[field]}
                    onChange={(event) => setData(field, event.target.value)}
                    placeholder={placeholder}
                    invalid={!!errors[field]}
                />
                <FieldError>{errors[field]}</FieldError>
            </Field>
        );
    }

    return (
        <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <StepHeader
                icon={IdCard}
                title="Seus Dados"
                subtitle={
                    identity.mode === 'challenge'
                        ? 'Confirme seus dados para prosseguir'
                        : 'Preencha seus dados para prosseguir'
                }
            />

            {(challengesCpf || challengesBirthDate) && (
                <div className="space-y-4">
                    {challengesCpf && (
                        <Field>
                            <Label htmlFor="challenge_cpf">CPF</Label>
                            <Input
                                id="challenge_cpf"
                                value={data.challenge_cpf}
                                onChange={(event) => setData('challenge_cpf', formatCpf(event.target.value))}
                                placeholder="000.000.000-00"
                                inputMode="numeric"
                                invalid={!!errors.challenge_cpf}
                            />
                            <FieldError>{errors.challenge_cpf}</FieldError>
                        </Field>
                    )}

                    {challengesBirthDate && (
                        <Field>
                            <Label htmlFor="challenge_birth_date">Data de nascimento</Label>
                            <Input
                                id="challenge_birth_date"
                                type="date"
                                value={data.challenge_birth_date}
                                onChange={(event) => setData('challenge_birth_date', event.target.value)}
                                invalid={!!errors.challenge_birth_date}
                            />
                            <FieldError>{errors.challenge_birth_date}</FieldError>
                        </Field>
                    )}

                    {/* A lockout reaches the CPF field even when only the date is challenged. */}
                    {!challengesCpf && <FieldError>{errors.challenge_cpf}</FieldError>}
                </div>
            )}

            {identity.declaresContractData && (
                <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                    {!challengesCpf && (
                        <Field className="sm:col-span-2">
                            <Label htmlFor="patient_cpf">CPF</Label>
                            <Input
                                id="patient_cpf"
                                value={data.patient_cpf}
                                onChange={(event) => setData('patient_cpf', formatCpf(event.target.value))}
                                placeholder="000.000.000-00"
                                inputMode="numeric"
                                invalid={!!errors.patient_cpf}
                            />
                            <FieldError>{errors.patient_cpf}</FieldError>
                        </Field>
                    )}

                    <Field>
                        <Label htmlFor="cep">CEP</Label>
                        <Input
                            id="cep"
                            value={data.cep}
                            onChange={(event) => setData('cep', formatCep(event.target.value))}
                            placeholder="00000-000"
                            inputMode="numeric"
                            invalid={!!errors.cep}
                        />
                        <FieldError>{errors.cep}</FieldError>
                    </Field>

                    {text('logradouro', 'Logradouro', 'Rua, avenida, travessa...')}
                    {text('numero', 'Número', '123')}
                    {text('complemento', 'Complemento', 'Apto, bloco... (opcional)')}
                    {text('bairro', 'Bairro', 'Centro')}
                    {text('cidade', 'Cidade', 'São Paulo')}

                    <Field>
                        <Label htmlFor="uf">UF</Label>
                        <Select
                            id="uf"
                            value={data.uf}
                            onChange={(event) => setData('uf', event.target.value)}
                            invalid={!!errors.uf}
                        >
                            <option value="">Selecione</option>
                            {ufs.map((uf) => (
                                <option key={uf} value={uf}>
                                    {uf}
                                </option>
                            ))}
                        </Select>
                        <FieldError>{errors.uf}</FieldError>
                    </Field>
                </div>
            )}

            {identity.declaresBirthDate && (
                <Field>
                    <Label htmlFor="patient_birth_date">Data de nascimento</Label>
                    <Input
                        id="patient_birth_date"
                        type="date"
                        value={data.patient_birth_date}
                        onChange={(event) => setData('patient_birth_date', event.target.value)}
                        invalid={!!errors.patient_birth_date}
                    />
                    <FieldError>{errors.patient_birth_date}</FieldError>
                </Field>
            )}

            <PrivacyNotice professional={professional} />

            <ContinueButton processing={processing} onClick={() => post(action, { preserveScroll: true })} />
        </div>
    );
}

/** A minor cannot bind themselves, so their legal guardian signs. */
export function GuardianStep({
    action,
    patientName,
    guardian,
    relationships,
}: {
    action: string;
    patientName: string;
    guardian: { name: string; cpf: string; relationship: string | null };
    relationships: Choice[];
}) {
    const { data, setData, post, processing, errors } = useForm({
        guardian_name: guardian.name,
        guardian_cpf: formatCpf(guardian.cpf),
        guardian_relationship: guardian.relationship ?? '',
    });

    return (
        <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <StepHeader icon={Users} title="Responsável Legal" subtitle={`Quem assina por ${patientName}`} />

            <Field>
                <Label htmlFor="guardian_name">Nome do responsável legal</Label>
                <Input
                    id="guardian_name"
                    value={data.guardian_name}
                    onChange={(event) => setData('guardian_name', event.target.value)}
                    invalid={!!errors.guardian_name}
                />
                <FieldError>{errors.guardian_name}</FieldError>
            </Field>

            <Field>
                <Label htmlFor="guardian_cpf">CPF do responsável</Label>
                <Input
                    id="guardian_cpf"
                    value={data.guardian_cpf}
                    onChange={(event) => setData('guardian_cpf', formatCpf(event.target.value))}
                    placeholder="000.000.000-00"
                    inputMode="numeric"
                    invalid={!!errors.guardian_cpf}
                />
                <FieldError>{errors.guardian_cpf}</FieldError>
            </Field>

            <Field>
                <Label htmlFor="guardian_relationship">Vínculo com o(a) paciente</Label>
                <Select
                    id="guardian_relationship"
                    value={data.guardian_relationship}
                    onChange={(event) => setData('guardian_relationship', event.target.value)}
                    invalid={!!errors.guardian_relationship}
                >
                    <option value="">Selecione</option>
                    {relationships.map((relationship) => (
                        <option key={relationship.value} value={relationship.value}>
                            {relationship.label}
                        </option>
                    ))}
                </Select>
                <FieldError>{errors.guardian_relationship}</FieldError>
            </Field>

            <ContinueButton processing={processing} onClick={() => post(action, { preserveScroll: true })} />
        </div>
    );
}

/**
 * The document as it will be printed, and the pad. Nobody from the clinic is
 * present on a remote signature, so nothing is attested: the signer accepts
 * the electronic means in its exact wording and signs.
 */
export function SignatureStep({
    action,
    title,
    subtitle,
    preview,
    electronicTerms,
    dateLine,
    onBack,
}: {
    action: string;
    title: string;
    subtitle?: string | null;
    preview: string;
    electronicTerms: string;
    dateLine: string;
    /** Returns to the questionnaire, for a document the signer answered. */
    onBack?: () => void;
}) {
    const [accepted, setAccepted] = useState(false);
    const { post, processing, errors, transform } = useForm({
        signature_data: '',
        accepted_electronic_terms: false,
    });

    function sign(dataUrl: string) {
        transform(() => ({ signature_data: dataUrl, accepted_electronic_terms: accepted }));
        post(action, { preserveScroll: true });
    }

    return (
        <>
            <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                <StepHeader icon={PenLine} title={title} subtitle={subtitle ?? undefined} />
            </div>

            <AgreementPreview html={preview} />

            <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                <label className="flex cursor-pointer items-start gap-3 rounded-xl border border-[#DBCAC5] bg-[#FAF5F5] p-3">
                    <input
                        type="checkbox"
                        checked={accepted}
                        onChange={(event) => setAccepted(event.target.checked)}
                        className="mt-0.5 size-4 shrink-0 rounded border-[#DBCAC5] text-[#C18080] focus:ring-[#C18080]"
                    />
                    <span className="text-[13px] leading-relaxed text-zinc-600">{electronicTerms}</span>
                </label>
                <FieldError>{errors.accepted_electronic_terms}</FieldError>

                <SignaturePad label="Assinatura do paciente" onCapture={sign} saving={processing || !accepted} />
                <FieldError>{errors.signature_data}</FieldError>

                <p className="text-center text-xs text-zinc-400">{processing ? 'Salvando...' : dateLine}</p>
            </div>

            {onBack && (
                <button
                    type="button"
                    onClick={onBack}
                    className="w-full rounded-2xl bg-zinc-100 py-2.5 text-sm font-medium text-zinc-500 transition-all active:scale-95"
                >
                    Voltar
                </button>
            )}
        </>
    );
}
