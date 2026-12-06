import { router } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';
import { FieldError, Input, Label, Select } from '@/components/form';

type Identification = 'sem_identificacao' | 'com_identificacao';
type Term = 'revogacao' | 'tratamento' | 'anos';

interface Props {
    patient: { id: number; name: string };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    preview: string;
    signing: SigningProps;
}

interface Choices {
    allows_divulgacao: boolean;
    allows_ensino: boolean;
    identification: Identification;
    prazo_tipo: Term;
    prazo_anos: string;
}

const checkboxClasses = 'mt-0.5 size-4 shrink-0 rounded border-zinc-300 text-[#C18080] focus:ring-[#C18080]';
const optionClasses =
    'flex cursor-pointer items-start gap-3 rounded-xl border border-zinc-100 p-3 transition-colors hover:bg-zinc-50';

/**
 * The Livewire `patients.agreements.image-authorization` page. Each use of
 * the images is chosen on its own, and refusing all of them is a valid
 * authorization: the clinical record does not depend on any of it.
 */
export default function ImageAuthorization({ patient, signedAt, printUrl, preview, signing }: Props) {
    const [replacing, setReplacing] = useState(false);
    const [choices, setChoices] = useState<Choices>({
        allows_divulgacao: false,
        allows_ensino: false,
        identification: 'sem_identificacao',
        prazo_tipo: 'revogacao',
        prazo_anos: '',
    });
    const [refreshing, setRefreshing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});
    const firstRender = useRef(true);

    const anyUse = choices.allows_divulgacao || choices.allows_ensino;

    useEffect(() => {
        if (firstRender.current) {
            firstRender.current = false;

            return;
        }

        const timer = window.setTimeout(() => {
            router.reload({
                only: ['preview'],
                data: { ...choices },
                onStart: () => setRefreshing(true),
                onFinish: () => setRefreshing(false),
            });
        }, 250);

        return () => window.clearTimeout(timer);
    }, [choices]);

    function choose<K extends keyof Choices>(field: K, value: Choices[K]) {
        setChoices((current) => ({ ...current, [field]: value }));
    }

    function sign(fields: SignatureFields) {
        setErrors({});
        router.post(
            `/patients/${patient.id}/agreements/image-authorization`,
            {
                ...choices,
                prazo_anos: choices.prazo_tipo === 'anos' && choices.prazo_anos !== '' ? choices.prazo_anos : null,
                ...fields,
                replaces_existing: replacing,
            },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => setErrors(failed),
            },
        );
    }

    return (
        <AgreementPage patient={patient} title="Autorização de Uso de Imagem">
            {signedAt !== null && !replacing ? (
                <SignedNotice signedAt={signedAt} printUrl={printUrl} onSignNewVersion={() => setReplacing(true)} />
            ) : (
                <>
                    <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <div>
                            <h2 className="font-serif text-base font-semibold text-[#2C2C2C]">O que você autoriza</h2>
                            <p className="mt-0.5 text-xs text-zinc-400">
                                As fotos do prontuário são obrigatórias por lei e não entram aqui. Estas escolhas são só
                                sobre divulgação, e você pode recusar todas.
                            </p>
                        </div>

                        <label className={optionClasses}>
                            <input
                                type="checkbox"
                                checked={choices.allows_divulgacao}
                                onChange={(event) => choose('allows_divulgacao', event.target.checked)}
                                className={checkboxClasses}
                            />
                            <span className="text-sm text-zinc-700">
                                Divulgação em redes sociais, site e materiais da clínica
                                <span className="block text-xs text-zinc-400">
                                    Instagram, Facebook, site e materiais de comunicação
                                </span>
                            </span>
                        </label>

                        <label className={optionClasses}>
                            <input
                                type="checkbox"
                                checked={choices.allows_ensino}
                                onChange={(event) => choose('allows_ensino', event.target.checked)}
                                className={checkboxClasses}
                            />
                            <span className="text-sm text-zinc-700">
                                Ensino e fins científicos
                                <span className="block text-xs text-zinc-400">
                                    Aulas, congressos e publicações técnicas
                                </span>
                            </span>
                        </label>

                        {anyUse ? (
                            <div className="space-y-3 pt-1">
                                <div className="grid gap-2">
                                    <Label htmlFor="identification">Identificação nas imagens</Label>
                                    <Select
                                        id="identification"
                                        value={choices.identification}
                                        onChange={(event) =>
                                            choose('identification', event.target.value as Identification)
                                        }
                                        invalid={!!errors.identification}
                                    >
                                        <option value="sem_identificacao">Sem meu nome, apenas a imagem</option>
                                        <option value="com_identificacao">Pode me identificar</option>
                                    </Select>
                                    <FieldError>{errors.identification}</FieldError>
                                </div>

                                <div className="grid gap-2">
                                    <Label htmlFor="prazo_tipo">Por quanto tempo</Label>
                                    <Select
                                        id="prazo_tipo"
                                        value={choices.prazo_tipo}
                                        onChange={(event) => choose('prazo_tipo', event.target.value as Term)}
                                        invalid={!!errors.prazo_tipo}
                                    >
                                        <option value="revogacao">Até que eu revogue</option>
                                        <option value="tratamento">Enquanto durar o tratamento</option>
                                        <option value="anos">Por um prazo determinado</option>
                                    </Select>
                                    <FieldError>{errors.prazo_tipo}</FieldError>
                                </div>

                                {choices.prazo_tipo === 'anos' && (
                                    <div className="grid gap-2">
                                        <Label htmlFor="prazo_anos">Anos</Label>
                                        <Input
                                            id="prazo_anos"
                                            type="number"
                                            min={1}
                                            max={50}
                                            value={choices.prazo_anos}
                                            onChange={(event) => choose('prazo_anos', event.target.value)}
                                            invalid={!!errors.prazo_anos}
                                        />
                                        <FieldError>{errors.prazo_anos}</FieldError>
                                    </div>
                                )}
                            </div>
                        ) : (
                            <p className="rounded-xl border border-zinc-100 bg-zinc-50 p-3 text-xs leading-relaxed text-zinc-500">
                                Nenhuma divulgação autorizada. As imagens ficam restritas ao prontuário, e isso não
                                afeta em nada o seu atendimento.
                            </p>
                        )}
                    </div>

                    <AgreementPreview html={preview} refreshing={refreshing} />

                    <InClinicSignature
                        patientName={patient.name}
                        signing={signing}
                        errors={errors}
                        processing={processing}
                        onSign={sign}
                    />
                </>
            )}
        </AgreementPage>
    );
}
