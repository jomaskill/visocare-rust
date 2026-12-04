import { ShieldCheck, TriangleAlert, Upload } from 'lucide-react';
import { type ReactNode, useRef, useState } from 'react';
import PublicPageLayout from '../../layouts/public-page';

interface Document {
    label: string;
    formattedCode: string;
    signedAt: string;
    signedAtUtc: string;
    version: string;
    byteSize: string;
    professional: string | null;
}

interface Signer {
    name: string;
    role: string;
    cpf: string | null;
    registry: string | null;
    channel: string;
    identity: string;
    representedName: string | null;
    guardianRelationship: string | null;
    attestedBy: string | null;
    identityDocument: string | null;
    ipAddress: string | null;
    signedAt: string;
    signedAtUtc: string;
}

interface Props {
    intact: boolean;
    caveat: string | null;
    document: Document;
    signers: Signer[];
    acceptedTerms: { version: string | null; text: string } | null;
    sha256: string;
}

export default function Verify({ intact, caveat, document, signers, acceptedTerms, sha256 }: Props) {
    return (
        <PublicPageLayout>
            <div className="space-y-4">
                {intact ? (
                    <div className="space-y-2 rounded-2xl border border-emerald-200 bg-white p-5 shadow-sm">
                        <div className="flex items-center gap-2">
                            <ShieldCheck className="size-6 text-emerald-600" aria-hidden="true" />
                            <h1 className="text-lg font-semibold text-emerald-700">Documento íntegro</h1>
                        </div>
                        <p className="text-sm text-zinc-600">
                            O arquivo arquivado confere com o resumo criptográfico registrado no momento da assinatura.
                            Nenhuma alteração posterior foi detectada.
                        </p>
                    </div>
                ) : (
                    <div className="space-y-2 rounded-2xl border border-red-200 bg-white p-5 shadow-sm">
                        <div className="flex items-center gap-2">
                            <TriangleAlert className="size-6 text-red-600" aria-hidden="true" />
                            <h1 className="text-lg font-semibold text-red-700">Integridade não confirmada</h1>
                        </div>
                        <p className="text-sm text-zinc-600">
                            Não foi possível confirmar que o arquivo arquivado corresponde ao resumo registrado. Procure
                            a clínica antes de considerar este documento válido.
                        </p>
                    </div>
                )}

                {caveat && (
                    <div className="space-y-1 rounded-2xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900">
                        <p className="font-medium">Ressalva sobre este registro</p>
                        <p>{caveat}</p>
                    </div>
                )}

                <Card>
                    <Heading>Documento</Heading>

                    <dl className="space-y-2 text-sm">
                        <Row term="Tipo">
                            <span className="font-medium">{document.label}</span>
                        </Row>
                        <Row term="Código de verificação">
                            <span className="font-mono">{document.formattedCode}</span>
                        </Row>
                        <Row term="Assinado em">
                            {document.signedAt}
                            <span className="block font-mono text-xs text-zinc-400">UTC {document.signedAtUtc}</span>
                        </Row>
                        <Row term="Versão do modelo">{document.version}</Row>
                        <Row term="Tamanho do arquivo">{document.byteSize} bytes</Row>
                        {document.professional && <Row term="Profissional responsável">{document.professional}</Row>}
                    </dl>
                </Card>

                <div className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <Heading>{signers.length > 1 ? 'Signatários' : 'Signatário'}</Heading>

                    {signers.map((signer, index) => (
                        <SignerDetails key={index} signer={signer} first={index === 0} />
                    ))}
                </div>

                {acceptedTerms && (
                    <div className="space-y-2 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <Heading>Aceite do meio eletrônico (versão {acceptedTerms.version})</Heading>
                        <p className="text-xs leading-relaxed text-zinc-600">{acceptedTerms.text}</p>
                    </div>
                )}

                <FileCheck expected={sha256} />

                <p className="px-1 text-[11px] leading-relaxed text-zinc-400">
                    Assinatura eletrônica aposta nos termos do art. 10, § 2º, da MP nº 2.200-2/2001, reunindo as
                    características da assinatura eletrônica avançada descritas no art. 4º, II, da Lei nº 14.063/2020, e
                    admitida como prova nos termos do art. 411, II, do Código de Processo Civil. A integridade é
                    verificável por provedor de assinatura, na forma do art. 784, § 4º, do Código de Processo Civil.
                </p>
            </div>
        </PublicPageLayout>
    );
}

function SignerDetails({ signer, first }: { signer: Signer; first: boolean }) {
    return (
        <div className={first ? 'space-y-2 text-sm' : 'space-y-2 border-t border-zinc-100 pt-4 text-sm'}>
            <p className="font-medium">
                {signer.name} <span className="font-normal text-zinc-400">· {signer.role}</span>
            </p>

            <dl className="space-y-1.5 text-xs text-zinc-600">
                {signer.cpf && (
                    <SignerRow term="CPF">
                        <span className="font-mono">{signer.cpf}</span>
                    </SignerRow>
                )}
                {signer.registry && <SignerRow term="Registro">{signer.registry}</SignerRow>}
                <SignerRow term="Forma de assinatura">{signer.channel}</SignerRow>
                <SignerRow term="Identificação">{signer.identity}</SignerRow>
                {signer.representedName && (
                    <SignerRow term="Representando">
                        {signer.representedName}
                        {signer.guardianRelationship && (
                            <span className="text-zinc-400"> · {signer.guardianRelationship}</span>
                        )}
                    </SignerRow>
                )}
                {signer.attestedBy && (
                    <SignerRow term="Conferida por">
                        {signer.attestedBy}
                        {signer.identityDocument && <span className="text-zinc-400"> · {signer.identityDocument}</span>}
                    </SignerRow>
                )}
                {signer.ipAddress && (
                    <SignerRow term="Endereço IP">
                        <span className="font-mono">{signer.ipAddress}</span>
                    </SignerRow>
                )}
                <SignerRow term="Data e hora">
                    {signer.signedAt}
                    <span className="block font-mono text-zinc-400">UTC {signer.signedAtUtc}</span>
                </SignerRow>
            </dl>
        </div>
    );
}

type CheckState = 'idle' | 'working' | 'match' | 'mismatch';

/** Third-party check, entirely client-side: nothing is uploaded. */
function FileCheck({ expected }: { expected: string }) {
    const input = useRef<HTMLInputElement>(null);
    const [state, setState] = useState<CheckState>('idle');
    const [fileName, setFileName] = useState('Nenhum arquivo selecionado');

    async function check(file: File | undefined) {
        if (!file) {
            setFileName('Nenhum arquivo selecionado');
            return;
        }

        setFileName(file.name);
        setState('working');

        const digest = await crypto.subtle.digest('SHA-256', await file.arrayBuffer());
        const actual = Array.from(new Uint8Array(digest))
            .map((byte) => byte.toString(16).padStart(2, '0'))
            .join('');

        setState(actual === expected ? 'match' : 'mismatch');
    }

    return (
        <Card>
            <Heading>Conferir o arquivo que você tem</Heading>

            <p className="text-xs text-zinc-500">
                Selecione o PDF que recebeu. O cálculo acontece no seu navegador — o arquivo não é enviado a lugar
                nenhum.
            </p>

            <div className="flex min-w-0 flex-col gap-2 sm:flex-row sm:items-center">
                <button
                    type="button"
                    onClick={() => input.current?.click()}
                    className="inline-flex min-h-11 shrink-0 items-center justify-center gap-2 rounded-xl bg-[#FAF5F5] px-4 py-2 text-xs font-semibold text-[#C18080] transition hover:bg-zinc-100 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#C18080]"
                >
                    <Upload className="size-4" aria-hidden="true" />
                    Selecionar PDF
                </button>
                <span className="min-w-0 truncate text-xs text-zinc-500" aria-live="polite">
                    {fileName}
                </span>
                <input
                    ref={input}
                    type="file"
                    accept="application/pdf"
                    tabIndex={-1}
                    aria-label="Selecionar arquivo PDF para verificação"
                    onChange={(event) => check(event.target.files?.[0])}
                    className="sr-only"
                />
            </div>

            {state === 'match' && (
                <p className="text-sm font-medium text-emerald-700">Confere. É exatamente o documento assinado.</p>
            )}
            {state === 'mismatch' && (
                <p className="text-sm font-medium text-red-700">
                    Não confere. Este arquivo não é o documento assinado.
                </p>
            )}

            <div className="min-w-0 space-y-1 pt-2">
                <p className="text-[11px] text-zinc-400">SHA-256 registrado</p>
                <code
                    data-testid="registered-sha256"
                    className="block w-full max-w-full min-w-0 break-all rounded-xl bg-[#FAF5F5] px-3 py-2 font-mono text-[10px] leading-relaxed text-zinc-600 select-all [overflow-wrap:anywhere] sm:text-[11px]"
                >
                    {expected}
                </code>
                <p className="text-[11px] text-zinc-400">
                    Confira por conta própria com <span className="font-mono">shasum -a 256 arquivo.pdf</span>
                </p>
            </div>
        </Card>
    );
}

function Card({ children }: { children: ReactNode }) {
    return <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">{children}</div>;
}

function Heading({ children }: { children: ReactNode }) {
    return <p className="text-xs font-semibold tracking-wider text-zinc-400 uppercase">{children}</p>;
}

function Row({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex justify-between gap-4">
            <dt className="text-zinc-500">{term}</dt>
            <dd className="text-right">{children}</dd>
        </div>
    );
}

function SignerRow({ term, children }: { term: string; children: ReactNode }) {
    return (
        <div className="flex justify-between gap-4">
            <dt className="text-zinc-400">{term}</dt>
            <dd className="text-right">{children}</dd>
        </div>
    );
}
