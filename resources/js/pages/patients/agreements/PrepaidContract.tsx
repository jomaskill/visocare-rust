import { router } from '@inertiajs/react';
import { ChevronLeft, FileCheck, Link as LinkIcon, LoaderCircle, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview } from '@/components/agreements/agreement-page';
import { ContractIdentity } from '@/components/agreements/contract-identity';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';
import { FieldError, Input, Label, Optional, Textarea } from '@/components/form';
import type { IdentityValues } from '@/components/patient-identity-fields';
import { SigningLinkShare } from '@/components/signing-link-share';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

/** The contract this page generated: on file, waiting only for the signature. */
interface GeneratedContract {
    id: number;
    formData: Record<string, unknown> | null;
    issuance: string | null;
    professionalSignedAt: string | null;
    professionalSignatureIsStale: boolean;
}

interface Props {
    patient: { id: number; name: string; phone: string | null };
    hasContractData: boolean;
    /** Whether the cadastro supports a signing link, or the clinic waived that. */
    linkAllowed: boolean;
    identity: IdentityValues;
    contract: GeneratedContract | null;
    preview: string | null;
    signing: SigningProps;
}

type Instalment = {
    vencimento: string;
    valor: string;
};

interface Terms {
    procedimento: string;
    areas: string;
    num_sessoes: string;
    insumo: string;
    valor_total: string;
    parcelas: Instalment[];
    prazo_execucao: string;
    valor_sessao_avulsa: string;
}

const LABEL = 'Contrato com Pagamento Antecipado';

const fieldClasses = 'rounded-xl border-zinc-200 bg-zinc-50 text-sm focus:ring-1 focus:ring-[#C18080]';

const termsFields = [
    'procedimento',
    'areas',
    'num_sessoes',
    'insumo',
    'valor_total',
    'prazo_execucao',
    'valor_sessao_avulsa',
];

/**
 * The Livewire `patients.agreements.contrato-pagamento-antecipado` page. The
 * clinic states the procedure and a free-form payment schedule, then
 * generates the contract: its PDF is filed with the professional's signature
 * on it, and the patient signs here or through the link at home.
 */
export default function PrepaidContract({
    patient,
    hasContractData,
    linkAllowed,
    identity,
    contract,
    preview,
    signing,
}: Props) {
    const [step, setStep] = useState<'form' | 'generated'>(contract === null ? 'form' : 'generated');
    const [terms, setTerms] = useState<Terms>(() => termsOf(contract));
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    const url = `/patients/${patient.id}/agreements/contrato-pagamento-antecipado`;
    const sum = scheduleSum(terms.parcelas);
    const total = centsOf(terms.valor_total);
    const balances = sum !== null && total !== null && sum === total;

    function fill(field: Exclude<keyof Terms, 'parcelas'>, value: string) {
        setTerms((current) => ({ ...current, [field]: value }));
    }

    function fillParcela(index: number, field: keyof Instalment, value: string) {
        setTerms((current) => ({
            ...current,
            parcelas: current.parcelas.map((parcela, position) =>
                position === index ? { ...parcela, [field]: value } : parcela,
            ),
        }));
    }

    function addParcela() {
        setTerms((current) => ({ ...current, parcelas: [...current.parcelas, { vencimento: '', valor: '' }] }));
    }

    function removeParcela(index: number) {
        setTerms((current) => {
            const parcelas = current.parcelas.filter((_, position) => position !== index);

            return { ...current, parcelas: parcelas.length > 0 ? parcelas : [{ vencimento: '', valor: '' }] };
        });
    }

    const visit = {
        preserveScroll: true,
        preserveState: 'errors' as const,
        onStart: () => setProcessing(true),
        onFinish: () => setProcessing(false),
        onError: (failed: Record<string, string>) => setErrors(failed),
    };

    function generate() {
        setErrors({});

        if (contract === null) {
            router.post(url, { ...terms }, visit);
        } else {
            router.put(`${url}/${contract.id}`, { ...terms }, visit);
        }
    }

    function sign(fields: SignatureFields) {
        if (contract === null) {
            return;
        }

        setErrors({});
        router.post(`${url}/${contract.id}/signature`, { ...fields }, visit);
    }

    function deleteContract() {
        if (
            contract === null ||
            !window.confirm(
                'Excluir este contrato? Ele ainda não foi assinado e o link de assinatura deixará de funcionar.',
            )
        ) {
            return;
        }

        router.delete(`${url}/${contract.id}`, visit);
    }

    return (
        <AgreementPage patient={patient} title={`Novo ${LABEL}`} back={backToDocuments(patient.id)}>
            {step === 'form' || contract === null || preview === null ? (
                <>
                    {!hasContractData && (
                        <ContractIdentity url={`${url}/identity`} identity={identity} error={errors.patient_identity} />
                    )}

                    <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                            Procedimento Contratado
                        </p>

                        <div className="space-y-2">
                            <Label htmlFor="procedimento">Procedimento(s)</Label>
                            <Textarea
                                id="procedimento"
                                rows={2}
                                value={terms.procedimento}
                                onChange={(event) => fill('procedimento', event.target.value)}
                                placeholder="Ex: Toxina botulínica, preenchimento labial..."
                                invalid={!!errors.procedimento}
                                className={`resize-none ${fieldClasses}`}
                            />
                            <FieldError>{errors.procedimento}</FieldError>
                        </div>

                        <div className="grid grid-cols-2 gap-4">
                            <div className="space-y-2">
                                <Label htmlFor="areas">
                                    Área(s) / região(ões) <Optional />
                                </Label>
                                <Input
                                    id="areas"
                                    value={terms.areas}
                                    onChange={(event) => fill('areas', event.target.value)}
                                    placeholder="Ex: terço superior da face"
                                    invalid={!!errors.areas}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.areas}</FieldError>
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="num_sessoes">Número de sessões / aplicações</Label>
                                <Input
                                    id="num_sessoes"
                                    value={terms.num_sessoes}
                                    onChange={(event) => fill('num_sessoes', event.target.value)}
                                    placeholder="Ex: 1 aplicação"
                                    invalid={!!errors.num_sessoes}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.num_sessoes}</FieldError>
                            </div>
                        </div>

                        <div className="space-y-2">
                            <Label htmlFor="insumo">
                                Insumo e quantidade estimada <Optional />
                            </Label>
                            <Input
                                id="insumo"
                                value={terms.insumo}
                                onChange={(event) => fill('insumo', event.target.value)}
                                placeholder="Ex: 50 unidades de toxina botulínica"
                                invalid={!!errors.insumo}
                                className={fieldClasses}
                            />
                            <FieldError>{errors.insumo}</FieldError>
                        </div>
                    </div>

                    <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <div>
                            <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                                Plano de Pagamento
                            </p>
                            <p className="mt-1 text-xs text-zinc-400">
                                O procedimento só é executado após a quitação integral.
                            </p>
                        </div>

                        <div className="space-y-2">
                            <Label htmlFor="valor_total">Valor total (R$)</Label>
                            <Input
                                id="valor_total"
                                value={terms.valor_total}
                                onChange={(event) => fill('valor_total', formatMoney(event.target.value))}
                                placeholder="0,00"
                                inputMode="numeric"
                                invalid={!!errors.valor_total}
                                className={fieldClasses}
                            />
                            <FieldError>{errors.valor_total}</FieldError>
                        </div>

                        <div className="space-y-3">
                            <div className="flex items-center justify-between">
                                <Label>Cronograma de pagamentos</Label>
                                <button
                                    type="button"
                                    onClick={addParcela}
                                    className="flex cursor-pointer items-center gap-1 text-xs font-medium text-[#C18080] transition-colors hover:text-[#a06060]"
                                >
                                    <Plus aria-hidden="true" className="size-3.5" />
                                    Adicionar parcela
                                </button>
                            </div>

                            <FieldError>{errors.parcelas}</FieldError>

                            <div className="space-y-2">
                                {terms.parcelas.map((parcela, index) => (
                                    <div key={index} className="flex items-start gap-2">
                                        <div className="flex size-9 shrink-0 items-center justify-center rounded-xl border border-[#E8DEDE] bg-[#FAF5F5] text-xs font-semibold text-[#C18080]">
                                            {index + 1}
                                        </div>
                                        <div className="flex-1 space-y-1">
                                            <Input
                                                type="date"
                                                aria-label={`Vencimento da parcela ${index + 1}`}
                                                value={parcela.vencimento}
                                                onChange={(event) =>
                                                    fillParcela(index, 'vencimento', event.target.value)
                                                }
                                                invalid={!!errors[`parcelas.${index}.vencimento`]}
                                                className={fieldClasses}
                                            />
                                            <FieldError>{errors[`parcelas.${index}.vencimento`]}</FieldError>
                                        </div>
                                        <div className="flex-1 space-y-1">
                                            <Input
                                                aria-label={`Valor da parcela ${index + 1}`}
                                                value={parcela.valor}
                                                onChange={(event) =>
                                                    fillParcela(index, 'valor', formatMoney(event.target.value))
                                                }
                                                placeholder="0,00"
                                                inputMode="numeric"
                                                invalid={!!errors[`parcelas.${index}.valor`]}
                                                className={fieldClasses}
                                            />
                                            <FieldError>{errors[`parcelas.${index}.valor`]}</FieldError>
                                        </div>
                                        <button
                                            type="button"
                                            onClick={() => removeParcela(index)}
                                            title="Remover parcela"
                                            className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-xl text-zinc-300 transition-colors hover:bg-red-50 hover:text-red-500"
                                        >
                                            <Trash2 aria-hidden="true" className="size-4" />
                                        </button>
                                    </div>
                                ))}
                            </div>

                            {sum !== null && (
                                <div
                                    className={cn(
                                        'flex items-center justify-between rounded-xl px-3 py-2 text-xs',
                                        balances ? 'bg-green-50 text-green-700' : 'bg-amber-50 text-amber-700',
                                    )}
                                >
                                    <span>Soma das parcelas</span>
                                    <span className="font-semibold">
                                        {brl(sum)}
                                        {!balances && ' · confira o valor total'}
                                    </span>
                                </div>
                            )}
                        </div>

                        <div className="grid grid-cols-2 gap-4">
                            <div className="space-y-2">
                                <Label htmlFor="prazo_execucao">Prazo para execução (dias após quitação)</Label>
                                <Input
                                    id="prazo_execucao"
                                    value={terms.prazo_execucao}
                                    onChange={(event) => fill('prazo_execucao', event.target.value)}
                                    placeholder="Ex: 30"
                                    invalid={!!errors.prazo_execucao}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.prazo_execucao}</FieldError>
                            </div>
                            <div className="space-y-2">
                                <Label htmlFor="valor_sessao_avulsa">
                                    Valor da sessão avulsa (R$) <Optional />
                                </Label>
                                <Input
                                    id="valor_sessao_avulsa"
                                    value={terms.valor_sessao_avulsa}
                                    onChange={(event) => fill('valor_sessao_avulsa', formatMoney(event.target.value))}
                                    placeholder="0,00"
                                    inputMode="numeric"
                                    invalid={!!errors.valor_sessao_avulsa}
                                    className={fieldClasses}
                                />
                                <FieldError>{errors.valor_sessao_avulsa}</FieldError>
                            </div>
                        </div>

                        <div className="space-y-1 rounded-xl border border-[#E8DEDE] bg-[#FAF5F5] p-4">
                            <p className="text-xs font-semibold text-[#2C2C2C]">Condições fixas do contrato</p>
                            <p className="text-xs text-zinc-500">
                                Multa por desistência do paciente: <strong>10%</strong> sobre os valores pagos.
                            </p>
                            <p className="text-xs text-zinc-500">
                                Devolução em até 10 dias úteis, corrigida pelo IPCA. Arrependimento sem custo em 7 dias.
                            </p>
                            <p className="text-xs text-zinc-500">
                                Crédito não caduca; contraindicação clínica devolve tudo, sem multa.
                            </p>
                        </div>

                        <button
                            type="button"
                            onClick={generate}
                            disabled={!hasContractData || processing}
                            className="flex w-full items-center justify-center gap-2 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95 disabled:opacity-60 disabled:hover:bg-[#C18080] disabled:active:scale-100"
                        >
                            {processing ? (
                                <>
                                    <LoaderCircle aria-hidden="true" className="size-4 animate-spin" />
                                    Gerando contrato...
                                </>
                            ) : contract === null ? (
                                'Gerar contrato'
                            ) : (
                                'Atualizar contrato'
                            )}
                        </button>

                        <FieldError>{errors.professional_registry}</FieldError>
                        <FieldError>{errors.professional_identity}</FieldError>
                        <FieldError>{errors.professional_terms}</FieldError>
                        <FieldError>{errors.contract}</FieldError>
                        {hasContractData && <FieldError>{errors.patient_identity}</FieldError>}

                        {!hasContractData && (
                            <p className="text-center text-xs text-amber-600">
                                Preencha os dados do paciente acima para liberar a geração do contrato.
                            </p>
                        )}

                        {contract !== null && (
                            <button
                                type="button"
                                onClick={() => {
                                    setTerms(termsOf(contract));
                                    setErrors({});
                                    setStep('generated');
                                }}
                                className="flex cursor-pointer items-center gap-1 text-sm text-zinc-400 transition-colors hover:text-zinc-600"
                            >
                                <ChevronLeft aria-hidden="true" className="size-4" />
                                Voltar ao contrato gerado
                            </button>
                        )}
                    </div>
                </>
            ) : (
                <>
                    <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <div className="flex items-start gap-3">
                            <FileCheck aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-[#C18080]" />
                            <div className="flex-1">
                                <p className="text-sm font-medium text-[#2C2C2C]">Contrato gerado</p>
                                <p className="mt-0.5 text-xs text-zinc-400">
                                    Já consta nos documentos da paciente. Falta apenas a assinatura.
                                </p>
                            </div>
                        </div>

                        {contract.professionalSignedAt !== null && (
                            <ProfessionalSignatureNotice
                                signedAt={contract.professionalSignedAt}
                                stale={contract.professionalSignatureIsStale}
                            />
                        )}

                        {contract.issuance !== null ? (
                            <div className="space-y-2">
                                <div className="flex items-center gap-2 rounded-xl border border-[#DBCAC5] bg-[#FAF5F5] px-3 py-2">
                                    <LinkIcon aria-hidden="true" className="size-3.5 shrink-0 text-[#C18080]" />
                                    <p className="flex-1 text-[11px] font-semibold text-[#2C2C2C]">Link ativo</p>
                                    <SigningLinkShare
                                        patientId={patient.id}
                                        documentType="contrato-pagamento-antecipado"
                                        modelId={contract.id}
                                        label={LABEL}
                                        issuance={contract.issuance}
                                        patientPhone={patient.phone}
                                    />
                                </div>

                                <p className="text-[10px] text-zinc-400">
                                    Válido por 7 dias. Enquanto ninguém assinar, editar os dados e gerar de novo
                                    atualiza este mesmo contrato.
                                </p>
                            </div>
                        ) : (
                            !linkAllowed && (
                                <p className="text-[11px] text-amber-700">
                                    Preencha o CPF e a data de nascimento do paciente para enviar um link de assinatura.
                                </p>
                            )
                        )}
                    </div>

                    <AgreementPreview html={preview} />

                    <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <p className="text-sm font-medium text-[#2C2C2C]">Assinar presencialmente</p>
                        <p className="mt-0.5 text-xs text-zinc-400">
                            Use o campo abaixo se a paciente for assinar neste aparelho agora.
                        </p>
                        <FieldError>{errors.patient_identity}</FieldError>
                        <FieldError>{errors.professional_registry}</FieldError>
                        <FieldError>{errors.professional_identity}</FieldError>
                        <FieldError>{errors.professional_terms}</FieldError>
                    </div>

                    <InClinicSignature
                        patientName={patient.name}
                        signing={signing}
                        errors={errors}
                        processing={processing}
                        onSign={sign}
                    />

                    <div className="flex items-center justify-between">
                        <button
                            type="button"
                            onClick={() => {
                                setErrors({});
                                setStep('form');
                            }}
                            className="flex cursor-pointer items-center gap-1 text-sm text-zinc-400 transition-colors hover:text-zinc-600"
                        >
                            <ChevronLeft aria-hidden="true" className="size-4" />
                            Editar dados do contrato
                        </button>

                        <button
                            type="button"
                            onClick={deleteContract}
                            disabled={processing}
                            className="flex cursor-pointer items-center gap-1 text-sm text-zinc-400 transition-colors hover:text-red-500"
                        >
                            <Trash2 aria-hidden="true" className="size-4" />
                            Excluir contrato
                        </button>
                    </div>
                </>
            )}
        </AgreementPage>
    );
}

/** When the professional's own signature went on, and whether it still covers the figures. */
function ProfessionalSignatureNotice({ signedAt, stale }: { signedAt: string; stale: boolean }) {
    return (
        <div
            className={cn(
                'space-y-1 rounded-xl border p-4',
                stale ? 'border-amber-200 bg-amber-50' : 'border-emerald-200 bg-emerald-50',
            )}
        >
            {stale ? (
                <>
                    <p className="text-xs font-semibold text-amber-900">Contrato alterado após sua assinatura</p>
                    <p className="text-[11px] leading-relaxed text-amber-800">
                        Sua assinatura foi aposta em {signedAt}, sobre valores diferentes dos atuais. Gere o contrato
                        novamente para assiná-lo como ele está agora.
                    </p>
                </>
            ) : (
                <>
                    <p className="text-xs font-semibold text-emerald-900">Sua assinatura foi aposta</p>
                    <p className="text-[11px] leading-relaxed text-emerald-800">
                        Em {signedAt}. A paciente assina a mesma via, e cada assinatura fica registrada com a sua
                        própria data, hora e origem.
                    </p>
                </>
            )}
        </div>
    );
}

function backToDocuments(patientId: number) {
    return { href: `/patients/${patientId}/agreements`, label: 'Voltar aos documentos' };
}

function termsOf(contract: GeneratedContract | null): Terms {
    const data = contract?.formData ?? {};
    const text = (field: string, fallback = '') => {
        const value = data[field];

        return typeof value === 'string' ? value : fallback;
    };

    const parcelas = Array.isArray(data.parcelas)
        ? (data.parcelas as Record<string, unknown>[]).map((parcela) => ({
              vencimento: typeof parcela.vencimento === 'string' ? parcela.vencimento : '',
              valor: typeof parcela.valor === 'string' ? parcela.valor : '',
          }))
        : [];

    const values = Object.fromEntries(termsFields.map((field) => [field, text(field)])) as Omit<Terms, 'parcelas'>;

    return {
        ...values,
        prazo_execucao: text('prazo_execucao', '30'),
        parcelas: parcelas.length > 0 ? parcelas : [{ vencimento: '', valor: '' }],
    };
}

/** Reads a masked amount, `1.200,00`, in centavos; `null` when it is not money. */
function centsOf(value: string): number | null {
    const match = /^(\d{1,3}(?:\.\d{3})*|\d+)(?:,(\d{1,2}))?$/.exec(value.trim());

    if (match === null) {
        return null;
    }

    return Number(match[1].replace(/\./g, '')) * 100 + Number((match[2] ?? '').padEnd(2, '0'));
}

/** The sum of every instalment that reads as money, `null` when none does. */
function scheduleSum(parcelas: Instalment[]): number | null {
    const amounts = parcelas.map((parcela) => centsOf(parcela.valor)).filter((cents) => cents !== null);

    return amounts.length === 0 ? null : amounts.reduce((sum, cents) => sum + cents, 0);
}

function brl(cents: number) {
    return `R$ ${formatMoney(String(cents)) || '0,00'}`;
}
