import { router } from '@inertiajs/react';
import { TriangleAlert } from 'lucide-react';
import { useState } from 'react';

import { AgreementPage, AgreementPreview, SignedNotice } from '@/components/agreements/agreement-page';
import {
    InClinicSignature,
    type SignatureFields,
    type SigningProps,
} from '@/components/agreements/in-clinic-signature';

interface Props {
    procedure: { id: number; categoryLabel: string };
    patient: { id: number; name: string };
    /** When the current version was signed, written out; null while unsigned. */
    signedAt: string | null;
    printUrl: string;
    /** The term as it will print, or null when the category has no template. */
    preview: string | null;
    signing: SigningProps;
}

/**
 * The Livewire `procedures.agreement` page: the procedure's consent term,
 * with the marking drawn into it read-only, signed in the clinic.
 */
export default function Agreement({ procedure, patient, signedAt, printUrl, preview, signing }: Props) {
    const [replacing, setReplacing] = useState(false);
    const [processing, setProcessing] = useState(false);
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});

    function sign(fields: SignatureFields) {
        setErrors({});
        router.post(
            `/procedures/${procedure.id}/agreement`,
            { ...fields, replaces_existing: replacing },
            {
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onError: (failed) => setErrors(failed),
            },
        );
    }

    return (
        <AgreementPage
            patient={{ id: patient.id, name: `${procedure.categoryLabel} · ${patient.name}` }}
            title="Termo de Consentimento"
        >
            {preview === null ? (
                <div className="flex items-center gap-3 rounded-2xl border border-amber-100 bg-amber-50 p-5">
                    <TriangleAlert aria-hidden="true" className="size-6 shrink-0 text-amber-500" />
                    <div>
                        <p className="text-sm font-medium text-amber-800">Termo não disponível</p>
                        <p className="mt-0.5 text-xs text-amber-600">
                            Ainda não há um modelo de termo para <strong>{procedure.categoryLabel}</strong>.
                        </p>
                    </div>
                </div>
            ) : signedAt !== null && !replacing ? (
                <SignedNotice signedAt={signedAt} printUrl={printUrl} onSignNewVersion={() => setReplacing(true)} />
            ) : (
                <>
                    <AgreementPreview html={preview} />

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
