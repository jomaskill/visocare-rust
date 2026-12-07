import { BadgeCheck, CircleCheck, Download, Info, Link2Off } from 'lucide-react';

import { ImageAuthorizationChoices } from '@/components/public-signing/image-authorization-choices';
import { StatusCard } from '@/components/public-signing/status-card';
import {
    GuardianStep,
    type Identity,
    IdentityStep,
    type Professional,
    SignatureStep,
} from '@/components/public-signing/steps';

import '@/components/agreements/agreement-preview.css';
import PublicPageLayout from '../../layouts/public-page';

type Step =
    | 'revoked'
    | 'already_signed'
    | 'identity'
    | 'blocked_minor'
    | 'guardian'
    | 'form'
    | 'signature'
    | 'complete';

interface Actions {
    identity: string;
    guardian: string;
    answers: string;
    signature: string;
}

interface Props {
    step: Step;
    document: { type: string; title: string };
    patient: { name: string };
    professional: Professional;
    identity: Identity;
    guardian: { name: string; cpf: string; relationship: string | null };
    relationships: { value: string; label: string }[];
    /** The document as it will be printed, sent only for the signature step. */
    preview: string | null;
    electronicTerms: string;
    dateLine: string;
    /** Each step's signed endpoint; null once nothing is left to sign. */
    actions: Actions | null;
    /** Handed over once, right after signing. */
    downloadUrl: string | null;
    downloadTtlMinutes: number;
    completedAt: string | null;
}

/**
 * The Livewire `PublicSign` page: a patient signs a document from the link
 * the clinic sent, proving who they are first.
 */
export default function Sign(props: Props) {
    return (
        <PublicPageLayout>
            <div className="mx-auto max-w-lg space-y-5">
                <Current {...props} />
            </div>
        </PublicPageLayout>
    );
}

function Current({
    step,
    document,
    patient,
    professional,
    identity,
    guardian,
    relationships,
    preview,
    electronicTerms,
    dateLine,
    actions,
    downloadUrl,
    downloadTtlMinutes,
    completedAt,
}: Props) {
    switch (step) {
        case 'already_signed':
            return (
                <StatusCard icon={BadgeCheck} tone="green" title="Este documento já foi assinado">
                    <p className="text-sm leading-relaxed text-zinc-500">
                        Não é necessário fazer mais nada. Se você acredita que isso é um engano, fale com a clínica.
                    </p>
                </StatusCard>
            );

        case 'revoked':
            return (
                <StatusCard icon={Link2Off} tone="zinc" title="Este link foi cancelado">
                    <p className="text-sm leading-relaxed text-zinc-500">
                        A clínica cancelou este link de assinatura. Peça um novo link antes de assinar.
                    </p>
                </StatusCard>
            );

        case 'blocked_minor':
            return (
                <StatusCard icon={Info} tone="amber" title="Assinatura presencial necessária">
                    <p className="text-sm leading-relaxed text-zinc-500">
                        Por ser menor de idade, {patient.name} precisa que o responsável legal assine presencialmente na
                        clínica. Entre em contato para agendar.
                    </p>
                </StatusCard>
            );

        case 'complete':
            return (
                <StatusCard icon={CircleCheck} tone="green" title="Termo assinado!">
                    <p className="text-sm leading-relaxed text-zinc-500">
                        Obrigado. Suas informações foram registradas com segurança.
                    </p>
                    {completedAt && <p className="pt-1 text-xs text-zinc-400">{completedAt}</p>}

                    {downloadUrl && (
                        <div className="space-y-2 pt-3">
                            <a
                                href={downloadUrl}
                                download
                                rel="noreferrer"
                                referrerPolicy="no-referrer"
                                className="inline-flex min-h-12 w-full items-center justify-center gap-2 rounded-2xl bg-[#C48383] px-5 py-3 text-sm font-semibold text-white shadow-sm transition hover:bg-[#B87373] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#C48383] active:scale-[0.98]"
                            >
                                <Download aria-hidden="true" className="size-5" />
                                <span>Baixar documento assinado</span>
                            </a>
                            <p className="text-xs leading-relaxed text-zinc-400">
                                Por segurança, o link expira em {downloadTtlMinutes} minutos.
                            </p>
                        </div>
                    )}

                    <p className="pt-1 text-xs text-zinc-400">Após o download, você já pode fechar esta página.</p>
                </StatusCard>
            );
    }

    if (actions === null) {
        return null;
    }

    switch (step) {
        case 'identity':
            return <IdentityStep action={actions.identity} identity={identity} professional={professional} />;

        case 'guardian':
            return (
                <GuardianStep
                    action={actions.guardian}
                    patientName={patient.name}
                    guardian={guardian}
                    relationships={relationships}
                />
            );

        case 'form':
            return document.type === 'image-authorization' ? (
                <ImageAuthorizationChoices action={actions.answers} />
            ) : null;

        case 'signature':
            return (
                <SignatureStep
                    action={actions.signature}
                    title={document.title}
                    preview={preview ?? ''}
                    electronicTerms={electronicTerms}
                    dateLine={dateLine}
                />
            );
    }
}
