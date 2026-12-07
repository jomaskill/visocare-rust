import { useForm } from '@inertiajs/react';

import { FieldError, Input, Label, Select } from '@/components/form';

import { ContinueButton } from './status-card';

type Identification = 'sem_identificacao' | 'com_identificacao';
type Term = 'revogacao' | 'tratamento' | 'anos';

const checkboxClasses = 'mt-0.5 size-4 shrink-0 rounded border-zinc-300 text-[#C18080] focus:ring-[#C18080]';
const optionClasses =
    'flex cursor-pointer items-start gap-3 rounded-xl border border-zinc-100 p-3 transition-colors hover:bg-zinc-50';

/**
 * The Livewire `_image-authorization-form` on the public link. Each use of the
 * images is chosen on its own, and refusing all of them is a valid answer.
 */
export function ImageAuthorizationChoices({ action }: { action: string }) {
    const { data, setData, post, processing, errors, transform } = useForm({
        allows_divulgacao: false,
        allows_ensino: false,
        identification: 'sem_identificacao' as Identification,
        prazo_tipo: 'revogacao' as Term,
        prazo_anos: '',
    });

    const anyUse = data.allows_divulgacao || data.allows_ensino;

    function proceed() {
        transform((choices) => ({
            ...choices,
            prazo_anos: choices.prazo_tipo === 'anos' && choices.prazo_anos !== '' ? choices.prazo_anos : null,
        }));
        post(action, { preserveScroll: true });
    }

    return (
        <>
            <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                <div>
                    <h2 className="font-serif text-base font-semibold text-[#2C2C2C]">O que você autoriza</h2>
                    <p className="mt-0.5 text-xs text-zinc-400">
                        As fotos do prontuário são obrigatórias por lei e não entram aqui. Estas escolhas são só sobre
                        divulgação, e você pode recusar todas.
                    </p>
                </div>

                <label className={optionClasses}>
                    <input
                        type="checkbox"
                        checked={data.allows_divulgacao}
                        onChange={(event) => setData('allows_divulgacao', event.target.checked)}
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
                        checked={data.allows_ensino}
                        onChange={(event) => setData('allows_ensino', event.target.checked)}
                        className={checkboxClasses}
                    />
                    <span className="text-sm text-zinc-700">
                        Ensino e fins científicos
                        <span className="block text-xs text-zinc-400">Aulas, congressos e publicações técnicas</span>
                    </span>
                </label>

                {anyUse ? (
                    <div className="space-y-3 pt-1">
                        <div className="grid gap-2">
                            <Label htmlFor="identification">Identificação nas imagens</Label>
                            <Select
                                id="identification"
                                value={data.identification}
                                onChange={(event) => setData('identification', event.target.value as Identification)}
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
                                value={data.prazo_tipo}
                                onChange={(event) => setData('prazo_tipo', event.target.value as Term)}
                                invalid={!!errors.prazo_tipo}
                            >
                                <option value="revogacao">Até que eu revogue</option>
                                <option value="tratamento">Enquanto durar o tratamento</option>
                                <option value="anos">Por um prazo determinado</option>
                            </Select>
                            <FieldError>{errors.prazo_tipo}</FieldError>
                        </div>

                        {data.prazo_tipo === 'anos' && (
                            <div className="grid gap-2">
                                <Label htmlFor="prazo_anos">Anos</Label>
                                <Input
                                    id="prazo_anos"
                                    type="number"
                                    min={1}
                                    max={50}
                                    value={data.prazo_anos}
                                    onChange={(event) => setData('prazo_anos', event.target.value)}
                                    invalid={!!errors.prazo_anos}
                                />
                                <FieldError>{errors.prazo_anos}</FieldError>
                            </div>
                        )}
                    </div>
                ) : (
                    <p className="rounded-xl border border-zinc-100 bg-zinc-50 p-3 text-xs leading-relaxed text-zinc-500">
                        Nenhuma divulgação autorizada. As imagens ficam restritas ao prontuário, e isso não afeta em
                        nada o seu atendimento.
                    </p>
                )}
            </div>

            <ContinueButton processing={processing} onClick={proceed}>
                Continuar para Assinatura
            </ContinueButton>
        </>
    );
}
