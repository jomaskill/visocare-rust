import { router } from '@inertiajs/react';
import { useMemo } from 'react';
import { toast } from 'sonner';

import { WhatsAppIcon } from '@/components/icons';
import {
    type DeliveryChannel,
    type SigningLink,
    shareMessagePrefix,
    signingLinkShare,
    whatsappDigits,
} from '@/lib/signing-link-share';

type Props = {
    patientId: number;
    /** The public signing route's `type` segment, such as `anamnese` or `procedure`. */
    documentType: string;
    modelId: number;
    /** The document's name, as the patient will read it. */
    label: string;
    /** The live issuance's ulid, when the page already knows it. */
    issuance?: string | null;
    /** False while the cadastro cannot support a challenge. */
    canShare?: boolean;
    /** The number on file; without a reachable one there is no WhatsApp button. */
    patientPhone?: string | null;
    /**
     * Which page asks for the first link. The documents centre lists every
     * patient, so its tap names only the document and the server finds the
     * patient among the professional's own.
     */
    scope?: 'patient' | 'documents';
};

type Answer = { link: SigningLink | null; notice: string | null };

/**
 * The two icons that send one document's signing link: copy it, or hand it
 * to WhatsApp. The first tap on a pending document issues its link, or
 * reuses the live one, and sends it in that same tap.
 */
export function SigningLinkShare({
    patientId,
    documentType,
    modelId,
    label,
    issuance = null,
    canShare = true,
    patientPhone = null,
    scope = 'patient',
}: Props) {
    const phone = whatsappDigits(patientPhone);

    const share = useMemo(
        () =>
            signingLinkShare({
                issuance,
                phone,
                messagePrefix: shareMessagePrefix(label),
                server: {
                    forIssuance: (ulid) => ask(`/signing-links/${encodeURIComponent(ulid)}/refresh`, {}),
                    forDocument: () =>
                        ask(
                            scope === 'documents' ? '/documents/signing-links' : `/patients/${patientId}/signing-links`,
                            {
                                document_type: documentType,
                                model_id: modelId,
                            },
                        ),
                    delivered: (ulid, channel) => void reportDelivery(ulid, channel),
                },
                notices: {
                    copied: () => toast.success('Link copiado!'),
                    unavailable: () => {
                        toast.error('Este link não está mais disponível.');
                        // The document was signed or the link cancelled meanwhile; the
                        // fresh page moves the row along.
                        router.reload();
                    },
                    failed: () => toast.error('Não foi possível enviar o link. Tente novamente.'),
                },
            }),
        [patientId, documentType, modelId, label, issuance, phone, scope],
    );

    if (!canShare) {
        return null;
    }

    return (
        <div className="flex shrink-0 items-center">
            <button
                type="button"
                onClick={() => void share.copy()}
                aria-label="Copiar link de assinatura"
                title="Copiar link de assinatura"
                className="inline-flex size-8 cursor-pointer items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-[#FAF5F5] hover:text-[#C18080] active:scale-95"
            >
                <ClipboardDocumentIcon className="size-4" />
            </button>

            {phone && (
                <button
                    type="button"
                    onClick={() => void share.whatsapp()}
                    aria-label="Enviar link pelo WhatsApp"
                    title="Enviar link pelo WhatsApp"
                    className="inline-flex size-8 cursor-pointer items-center justify-center rounded-lg transition-colors hover:bg-emerald-50 active:scale-95"
                >
                    <WhatsAppIcon className="size-4 text-emerald-600" />
                </button>
            )}
        </div>
    );
}

async function ask(url: string, body: Record<string, unknown>): Promise<SigningLink | null> {
    const response = await post(url, body);

    if (!response.ok) {
        throw new Error(`Signing link request failed with ${response.status}`);
    }

    const answer = (await response.json()) as Answer;

    if (answer.notice) {
        toast.warning(answer.notice);
    }

    return answer.link;
}

function reportDelivery(ulid: string, channel: DeliveryChannel) {
    return post(`/signing-links/${encodeURIComponent(ulid)}/deliveries`, { channel }).catch(() => undefined);
}

function post(url: string, body: Record<string, unknown>) {
    return fetch(url, {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': xsrfToken(),
        },
        body: JSON.stringify(body),
    });
}

function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((entry) => entry.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

function ClipboardDocumentIcon({ className }: { className?: string }) {
    return (
        <svg
            xmlns="http://www.w3.org/2000/svg"
            fill="none"
            viewBox="0 0 24 24"
            strokeWidth={1.5}
            stroke="currentColor"
            aria-hidden="true"
            className={`shrink-0 ${className ?? ''}`}
        >
            <path
                strokeLinecap="round"
                strokeLinejoin="round"
                d="M8.25 7.5V6.108c0-1.135.845-2.098 1.976-2.192.373-.03.748-.057 1.123-.08M15.75 18H18a2.25 2.25 0 0 0 2.25-2.25V6.108c0-1.135-.845-2.098-1.976-2.192a48.424 48.424 0 0 0-1.123-.08M15.75 18.75v-1.875a3.375 3.375 0 0 0-3.375-3.375h-1.5a1.125 1.125 0 0 1-1.125-1.125v-1.5A3.375 3.375 0 0 0 6.375 7.5H5.25m11.9-3.664A2.251 2.251 0 0 0 15 2.25h-1.5a2.251 2.251 0 0 0-2.15 1.586m5.8 0c.065.21.1.433.1.664v.75h-6V4.5c0-.231.035-.454.1-.664M6.75 7.5H4.875c-.621 0-1.125.504-1.125 1.125v12c0 .621.504 1.125 1.125 1.125h9.75c.621 0 1.125-.504 1.125-1.125V16.5a9 9 0 0 0-9-9Z"
            />
        </svg>
    );
}
