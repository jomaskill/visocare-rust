import { CalendarDays, Info } from 'lucide-react';

import { StatusCard } from '@/components/public-signing/status-card';
import { IdentityForm } from '@/components/result-page/identity-form';
import { ProcedureResultCard, type ProcedureResult } from '@/components/result-page/procedure-result';
import PublicPageLayout from '@/layouts/public-page';

interface ExpectedReturn {
    category: string;
    name: string;
    date: string;
    due: boolean;
}

interface Props {
    step: 'unavailable' | 'identity' | 'open';
    token: string;
    professional: { name: string; registration: string | null };
    /** Sent only once the visitor has proved they are the patient. */
    record: {
        patientName: string;
        procedures: ProcedureResult[];
        returns: ExpectedReturn[];
    } | null;
}

/** "Meu Resultado": the patient's private page about their own treatment. */
export default function Show({ step, token, professional, record }: Props) {
    return (
        <PublicPageLayout>
            <div className="mx-auto max-w-lg space-y-6">
                {step === 'unavailable' && (
                    <StatusCard icon={Info} tone="amber" title="Página indisponível">
                        <p className="text-sm leading-relaxed text-zinc-500">
                            Fale com {professional.name} para voltar a ter acesso.
                        </p>
                    </StatusCard>
                )}

                {step === 'identity' && <IdentityForm token={token} professionalName={professional.name} />}

                {record && (
                    <>
                        <header className="space-y-1">
                            <h1 className="font-serif text-2xl font-semibold text-[#2C2C2C]">Meu Resultado</h1>
                            <p className="text-sm text-zinc-600">{record.patientName}</p>
                            <p className="text-sm text-zinc-500">
                                {professional.name}
                                {professional.registration && ` · ${professional.registration}`}
                            </p>
                        </header>

                        {record.returns.length > 0 && (
                            <section aria-labelledby="retornos" className="space-y-3">
                                <h2 id="retornos" className="font-serif text-lg font-semibold text-[#2C2C2C]">
                                    Retorno previsto
                                </h2>
                                <ul className="divide-y divide-zinc-100 rounded-2xl border border-zinc-100 bg-white px-5 shadow-sm">
                                    {record.returns.map((expected) => (
                                        <li key={expected.category} className="flex items-start gap-3 py-4">
                                            <CalendarDays
                                                aria-hidden="true"
                                                className="mt-0.5 size-5 shrink-0 text-[#C18080]"
                                            />
                                            <div>
                                                <p className="text-sm font-medium text-zinc-800">{expected.name}</p>
                                                <p className="text-sm text-zinc-500">
                                                    {expected.date}
                                                    {expected.due && ' · já pode voltar'}
                                                </p>
                                            </div>
                                        </li>
                                    ))}
                                </ul>
                            </section>
                        )}

                        <section aria-labelledby="procedimentos" className="space-y-3">
                            <h2 id="procedimentos" className="font-serif text-lg font-semibold text-[#2C2C2C]">
                                Procedimentos
                            </h2>
                            {record.procedures.length === 0 ? (
                                <p className="text-sm text-zinc-500">Nenhum procedimento registrado ainda.</p>
                            ) : (
                                record.procedures.map((procedure) => (
                                    <ProcedureResultCard key={procedure.id} procedure={procedure} />
                                ))
                            )}
                        </section>
                    </>
                )}
            </div>
        </PublicPageLayout>
    );
}
