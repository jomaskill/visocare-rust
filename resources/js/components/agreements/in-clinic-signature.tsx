import { LoaderCircle, RotateCcw } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { Field, FieldError, Input, Label, Select } from '@/components/form';
import { formatCpf } from '@/lib/masks';

const HEIGHT = 140;

interface Choice {
    value: string;
    label: string;
}

/** What the server sends every agreement page for taking a signature. */
export interface SigningProps {
    requiresGuardian: boolean;
    guardian: { name: string; cpf: string; relationship: string | null };
    relationships: Choice[];
    identityDocuments: Choice[];
    electronicTerms: string;
    dateLine: string;
    professional: { name: string; registration: string | null };
}

/** The fields an in-clinic signature submits alongside the document's own. */
export interface SignatureFields {
    signature_data: string;
    accepted_electronic_terms: boolean;
    identity_attested: boolean;
    identity_document_type: string | null;
    guardian_name: string | null;
    guardian_cpf: string | null;
    guardian_relationship: string | null;
}

/**
 * Who signs, and the pad they sign on. A minor's guardian is identified
 * first; the signer accepts the electronic means in its exact wording; the
 * professional attests they checked a photo ID. Nothing is sent until all of
 * that is done.
 */
export function InClinicSignature({
    patientName,
    signing,
    errors,
    processing,
    onSign,
}: {
    patientName: string;
    signing: SigningProps;
    errors: Record<string, string | undefined>;
    processing: boolean;
    onSign: (fields: SignatureFields) => void;
}) {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const drawing = useRef(false);
    const [hasSignature, setHasSignature] = useState(false);
    const [accepted, setAccepted] = useState(false);
    const [attested, setAttested] = useState(false);
    const [documentType, setDocumentType] = useState('');
    const [guardianName, setGuardianName] = useState(signing.guardian.name);
    const [guardianCpf, setGuardianCpf] = useState(formatCpf(signing.guardian.cpf));
    const [guardianRelationship, setGuardianRelationship] = useState(signing.guardian.relationship ?? '');

    const canSubmit = hasSignature && accepted && attested && !processing;

    const prepare = useCallback(() => {
        const canvas = canvasRef.current;
        const parent = canvas?.parentElement;
        const context = canvas?.getContext('2d');

        if (!canvas || !parent || !context) {
            return;
        }

        const width = parent.getBoundingClientRect().width;
        const ratio = window.devicePixelRatio || 1;

        canvas.width = width * ratio;
        canvas.height = HEIGHT * ratio;
        canvas.style.width = `${width}px`;
        canvas.style.height = `${HEIGHT}px`;
        context.scale(ratio, ratio);
        context.strokeStyle = '#1a1a1a';
        context.lineWidth = 2;
        context.lineCap = 'round';
        context.lineJoin = 'round';
    }, []);

    useEffect(() => {
        prepare();

        window.addEventListener('resize', prepare);

        return () => window.removeEventListener('resize', prepare);
    }, [prepare]);

    function positionOf(event: React.PointerEvent<HTMLCanvasElement>) {
        const rect = event.currentTarget.getBoundingClientRect();

        return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    }

    function start(event: React.PointerEvent<HTMLCanvasElement>) {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);

        const context = canvasRef.current?.getContext('2d');

        if (!context) {
            return;
        }

        const { x, y } = positionOf(event);

        drawing.current = true;
        context.beginPath();
        context.moveTo(x, y);
    }

    function draw(event: React.PointerEvent<HTMLCanvasElement>) {
        if (!drawing.current) {
            return;
        }

        event.preventDefault();

        const context = canvasRef.current?.getContext('2d');

        if (!context) {
            return;
        }

        const { x, y } = positionOf(event);

        context.lineTo(x, y);
        context.stroke();
        setHasSignature(true);
    }

    function stop() {
        drawing.current = false;
    }

    function clear() {
        prepare();
        setHasSignature(false);
    }

    function submit() {
        const dataUrl = canvasRef.current?.toDataURL('image/png');

        if (!canSubmit || !dataUrl) {
            return;
        }

        onSign({
            signature_data: dataUrl,
            accepted_electronic_terms: accepted,
            identity_attested: attested,
            identity_document_type: attested && documentType ? documentType : null,
            guardian_name: signing.requiresGuardian ? guardianName : null,
            guardian_cpf: signing.requiresGuardian ? guardianCpf : null,
            guardian_relationship: signing.requiresGuardian ? guardianRelationship || null : null,
        });
    }

    return (
        <>
            {signing.requiresGuardian && (
                <div className="space-y-3 rounded-xl border border-amber-200 bg-amber-50 p-4">
                    <div>
                        <p className="text-sm font-medium text-amber-900">Assinatura do responsável legal</p>
                        <p className="mt-0.5 text-xs leading-relaxed text-amber-800">
                            {patientName} é menor de idade, e por isso quem assina é o(a) responsável legal. O documento
                            registra os dois nomes.
                        </p>
                    </div>

                    <div className="space-y-3">
                        <Field>
                            <Label htmlFor="guardian_name">Nome do responsável legal</Label>
                            <Input
                                id="guardian_name"
                                value={guardianName}
                                onChange={(event) => setGuardianName(event.target.value)}
                                invalid={!!errors.guardian_name}
                            />
                            <FieldError>{errors.guardian_name}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="guardian_cpf">CPF do responsável</Label>
                            <Input
                                id="guardian_cpf"
                                value={guardianCpf}
                                onChange={(event) => setGuardianCpf(formatCpf(event.target.value))}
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
                                value={guardianRelationship}
                                onChange={(event) => setGuardianRelationship(event.target.value)}
                                invalid={!!errors.guardian_relationship}
                            >
                                <option value="">Selecione</option>
                                {signing.relationships.map((relationship) => (
                                    <option key={relationship.value} value={relationship.value}>
                                        {relationship.label}
                                    </option>
                                ))}
                            </Select>
                            <FieldError>{errors.guardian_relationship}</FieldError>
                        </Field>
                    </div>
                </div>
            )}

            <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                <div className="flex items-center justify-between">
                    <p className="text-sm font-medium text-[#2C2C2C]">Assinatura do paciente</p>
                    <button
                        type="button"
                        onClick={clear}
                        className="flex items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-[#C18080]"
                    >
                        <RotateCcw aria-hidden="true" className="size-3.5" />
                        Limpar
                    </button>
                </div>

                <div className="relative touch-none overflow-hidden rounded-xl border-2 border-dashed border-[#DBCAC5] bg-[#FAF5F5]">
                    <canvas
                        ref={canvasRef}
                        onPointerDown={start}
                        onPointerMove={draw}
                        onPointerUp={stop}
                        onPointerLeave={stop}
                        onPointerCancel={stop}
                        className="block w-full cursor-crosshair"
                    />
                    {!hasSignature && (
                        <p className="pointer-events-none absolute inset-0 flex items-center justify-center text-sm text-zinc-400 select-none">
                            Assine aqui com o dedo
                        </p>
                    )}
                </div>
                <FieldError>{errors.signature_data}</FieldError>

                <p className="text-center text-xs text-zinc-400">{signing.dateLine}</p>

                <PrivacyNotice professional={signing.professional} />

                <label className="flex cursor-pointer items-start gap-3 rounded-xl border border-[#DBCAC5] bg-[#FAF5F5] p-3">
                    <input
                        type="checkbox"
                        checked={accepted}
                        onChange={(event) => setAccepted(event.target.checked)}
                        className="mt-0.5 size-4 shrink-0 rounded border-[#DBCAC5] text-[#C18080] focus:ring-[#C18080]"
                    />
                    <span className="text-[13px] leading-relaxed text-zinc-600">{signing.electronicTerms}</span>
                </label>
                <FieldError>{errors.accepted_electronic_terms}</FieldError>

                <div className="space-y-2 rounded-xl border border-zinc-200 bg-zinc-50 p-3">
                    <label className="flex cursor-pointer items-start gap-3">
                        <input
                            type="checkbox"
                            checked={attested}
                            onChange={(event) => setAttested(event.target.checked)}
                            className="mt-0.5 size-4 shrink-0 rounded border-zinc-300 text-[#C18080] focus:ring-[#C18080]"
                        />
                        <span className="text-[13px] leading-relaxed text-zinc-600">
                            Conferi a identidade do(a) signatário(a) mediante documento oficial com foto.
                        </span>
                    </label>

                    {attested && (
                        <div className="pl-7">
                            <select
                                value={documentType}
                                onChange={(event) => setDocumentType(event.target.value)}
                                aria-label="Documento conferido"
                                className="w-full rounded-lg border border-zinc-200 bg-white px-2 py-1.5 text-xs text-zinc-600 focus:ring-1 focus:ring-[#C18080] focus:outline-none"
                            >
                                <option value="">Documento conferido (opcional)</option>
                                {signing.identityDocuments.map((document) => (
                                    <option key={document.value} value={document.value}>
                                        {document.label}
                                    </option>
                                ))}
                            </select>
                        </div>
                    )}
                </div>
                <FieldError>{errors.identity_attested}</FieldError>
                <FieldError>{errors.professional_registry}</FieldError>
                <FieldError>{errors.professional_terms}</FieldError>

                <button
                    type="button"
                    onClick={submit}
                    disabled={!canSubmit}
                    className={`flex w-full items-center justify-center gap-2 rounded-2xl py-3 text-sm font-medium transition-all ${
                        canSubmit
                            ? 'bg-[#C18080] text-white active:scale-95'
                            : 'cursor-not-allowed bg-zinc-100 text-zinc-400'
                    }`}
                >
                    {processing && <LoaderCircle aria-hidden="true" className="size-4 animate-spin" />}
                    <span>Assinar e Salvar Termo</span>
                </button>
            </div>
        </>
    );
}

/**
 * What the clinic records to prove the signature, said before the person
 * signs (LGPD arts. 8º § 1º and 9º).
 */
function PrivacyNotice({ professional }: { professional: SigningProps['professional'] }) {
    return (
        <div className="space-y-1.5 rounded-xl border border-zinc-200 bg-zinc-50 p-3">
            <p className="text-[11px] font-semibold tracking-wider text-zinc-400 uppercase">
                Como esta assinatura é comprovada
            </p>

            <p className="text-[11px] leading-relaxed text-zinc-500">
                Para comprovar a autoria e a integridade da assinatura, registramos: nome, CPF, data de nascimento,
                endereço IP, identificação do dispositivo (user agent), data e hora, e a imagem da assinatura. Esses
                dados são usados apenas para essa finalidade e para a guarda do documento pelo prazo legal.
            </p>

            <p className="text-[11px] leading-relaxed text-zinc-500">
                Base legal: art. 7º, II e V, e art. 11, II, "f", da Lei nº 13.709/2018 (LGPD). Responsável pelo
                tratamento: {professional.name}
                {professional.registration ? ` — ${professional.registration}` : ''}. Você pode solicitar informações
                sobre seus dados a qualquer momento (art. 18 da LGPD).
            </p>
        </div>
    );
}
