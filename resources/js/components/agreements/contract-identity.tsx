import { router } from '@inertiajs/react';
import { LoaderCircle, TriangleAlert } from 'lucide-react';
import { useState } from 'react';

import { FieldError } from '@/components/form';
import { type IdentityValues, PatientIdentityFields } from '@/components/patient-identity-fields';
import { formatCpf } from '@/lib/masks';

/**
 * The patient's CPF and address, filled in on a contract page: a contract
 * identifies the CONTRATANTE by both, so it cannot be prepared or signed
 * while either is missing.
 */
export function ContractIdentity({
    url,
    identity,
    error,
}: {
    /** Where the fields are saved (`PUT`). */
    url: string;
    identity: IdentityValues;
    /** The page's own refusal, when it was asked to go on without them. */
    error?: string;
}) {
    const [values, setValues] = useState<IdentityValues>({ ...identity, cpf: formatCpf(identity.cpf) });
    const [errors, setErrors] = useState<Partial<Record<keyof IdentityValues, string>>>({});
    const [processing, setProcessing] = useState(false);

    function save() {
        router.put(
            url,
            { ...values },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setProcessing(true),
                onFinish: () => setProcessing(false),
                onSuccess: () => setErrors({}),
                onError: (failed) => setErrors(failed),
            },
        );
    }

    return (
        <div className="space-y-5 rounded-2xl border border-amber-200 bg-white p-5 shadow-sm">
            <div className="flex items-start gap-3">
                <TriangleAlert aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-amber-500" />
                <div>
                    <p className="text-sm font-medium text-[#2C2C2C]">Dados do Paciente</p>
                    <p className="mt-0.5 text-xs text-zinc-400">
                        O contrato identifica o CONTRATANTE por CPF e endereço. Preencha para continuar.
                    </p>
                </div>
            </div>

            <FieldError>{error}</FieldError>

            <PatientIdentityFields
                values={values}
                errors={errors}
                onChange={(field, value) => setValues((current) => ({ ...current, [field]: value }))}
            />

            <button
                type="button"
                onClick={save}
                disabled={processing}
                className="flex w-full items-center justify-center gap-1 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95 disabled:opacity-60"
            >
                {processing ? <LoaderCircle aria-hidden="true" className="size-4 animate-spin" /> : 'Salvar dados'}
            </button>
        </div>
    );
}
