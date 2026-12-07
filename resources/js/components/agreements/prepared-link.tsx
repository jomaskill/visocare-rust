import { Link as LinkIcon } from 'lucide-react';

import { FieldError } from '@/components/form';
import { SigningLinkShare } from '@/components/signing-link-share';

/** The unsigned document a contract page prepared, and its live link. */
export interface PreparedDraft {
    id: number;
    formData: Record<string, unknown> | null;
    issuance: string | null;
}

/**
 * The other way to get a contract signed: the clinic saves it as filled in
 * and the patient reads and signs it on their own device. Once a link is
 * live it shows as one line with the copy and WhatsApp icons; editing the
 * figures offers the button again, which rewrites the same draft and keeps
 * the same link.
 */
export function PreparedLink({
    patient,
    documentType,
    label,
    draft,
    changed,
    processing,
    error,
    onGenerate,
}: {
    patient: { id: number; phone: string | null };
    /** The public signing route's `type` segment, such as `contrato-prestacao-servicos`. */
    documentType: string;
    /** The document's name, as the patient will read it. */
    label: string;
    draft: PreparedDraft | null;
    /** Whether the form no longer says what the draft says. */
    changed: boolean;
    processing: boolean;
    error?: string;
    onGenerate: () => void;
}) {
    const live = draft !== null && draft.issuance !== null && !changed;

    return (
        <div className="space-y-2 border-t border-zinc-100 pt-2">
            {live ? (
                <div className="flex items-center gap-2 rounded-xl border border-[#DBCAC5] bg-[#FAF5F5] px-3 py-2">
                    <LinkIcon aria-hidden="true" className="size-3.5 shrink-0 text-[#C18080]" />
                    <p className="flex-1 text-[11px] font-semibold text-[#2C2C2C]">Link ativo</p>
                    <SigningLinkShare
                        patientId={patient.id}
                        documentType={documentType}
                        modelId={draft.id}
                        label={label}
                        issuance={draft.issuance}
                        patientPhone={patient.phone}
                    />
                </div>
            ) : (
                <>
                    <button
                        type="button"
                        onClick={onGenerate}
                        disabled={processing}
                        className="w-full rounded-xl border border-[#DBCAC5] bg-white py-2.5 text-sm font-medium text-[#C18080] transition-all hover:bg-[#FAF5F5] active:scale-95 disabled:opacity-60"
                    >
                        Gerar link para a paciente assinar
                    </button>
                    <FieldError>{error}</FieldError>
                </>
            )}
        </div>
    );
}
