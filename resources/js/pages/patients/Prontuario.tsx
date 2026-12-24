import { Link, usePage } from '@inertiajs/react';
import { ArrowLeft, Download, TriangleAlert } from 'lucide-react';
import { useState } from 'react';

import { DossierCard } from '@/components/patients/dossier-card';
import AppLayout from '@/layouts/app';
import { cn } from '@/lib/utils';

type Category =
    | 'toxina_botulinica'
    | 'bio_stimulator'
    | 'lips_filling'
    | 'facial_filling'
    | 'skinbooster'
    | 'microagulhamento'
    | 'pdo_liso'
    | 'pdo_farpado'
    | 'peel'
    | 'laser'
    | 'melasma'
    | 'lipo_enzimatica'
    | 'other';

interface Procedure {
    id: number;
    title: string;
    category: Category;
    categoryLabel: string;
    date: string;
    returns: number;
}

interface Props {
    patient: { id: number; name: string };
    procedures: Procedure[];
    hasAnamnese: boolean;
    hasSignature: boolean;
}

const categoryTones: Record<Category, string> = {
    toxina_botulinica: 'bg-purple-100 text-purple-700',
    bio_stimulator: 'bg-green-100 text-green-700',
    lips_filling: 'bg-rose-100 text-rose-700',
    facial_filling: 'bg-pink-100 text-pink-700',
    skinbooster: 'bg-blue-100 text-blue-700',
    microagulhamento: 'bg-teal-100 text-teal-700',
    pdo_liso: 'bg-indigo-100 text-indigo-700',
    pdo_farpado: 'bg-violet-100 text-violet-700',
    peel: 'bg-amber-100 text-amber-700',
    laser: 'bg-orange-100 text-orange-700',
    melasma: 'bg-fuchsia-100 text-fuchsia-700',
    lipo_enzimatica: 'bg-cyan-100 text-cyan-700',
    other: 'bg-gray-100 text-gray-700',
};

const missingSelection = 'Selecione ao menos um procedimento.';

/** The Livewire `patients.prontuario` page: pick the procedures, download the PDF. */
export default function Prontuario({ patient, procedures, hasAnamnese, hasSignature }: Props) {
    const serverError = usePage<{ errors?: Record<string, string> }>().props.errors?.procedures;
    const [selected, setSelected] = useState<number[]>([]);
    const [error, setError] = useState<string | undefined>(serverError);
    const ready = hasAnamnese && hasSignature;

    function toggle(id: number, checked: boolean) {
        setSelected((current) => (checked ? [...current, id] : current.filter((other) => other !== id)));
    }

    function generate() {
        if (selected.length === 0) {
            setError(missingSelection);

            return;
        }

        setError(undefined);

        const query = new URLSearchParams();
        selected.forEach((id) => query.append('procedures[]', String(id)));

        // A full navigation, not an Inertia visit: the answer is a PDF the
        // browser saves while this page stays put.
        window.location.href = `/patients/${patient.id}/prontuario/pdf?${query.toString()}`;
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <div className="flex items-center gap-3">
                    <button
                        type="button"
                        onClick={() => window.history.back()}
                        aria-label="Voltar"
                        className="flex size-9 items-center justify-center rounded-xl border border-zinc-100 bg-white text-zinc-400 shadow-sm transition-colors hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </button>
                    <div>
                        <p className="text-xs text-zinc-400">{patient.name}</p>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Gerar Prontuário</h1>
                    </div>
                </div>

                {!ready && (
                    <div className="space-y-3">
                        {!hasAnamnese && (
                            <div className="flex items-start gap-3 rounded-2xl border border-amber-200 bg-amber-50 px-5 py-4">
                                <TriangleAlert aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-amber-500" />
                                <div>
                                    <p className="text-sm font-semibold text-amber-800">Anamnese não preenchida</p>
                                    <p className="mt-0.5 text-xs text-amber-600">
                                        O paciente precisa ter a anamnese assinada para gerar o prontuário.
                                    </p>
                                </div>
                            </div>
                        )}

                        {!hasSignature && (
                            <div className="flex items-start gap-3 rounded-2xl border border-amber-200 bg-amber-50 px-5 py-4">
                                <TriangleAlert aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-amber-500" />
                                <div className="flex-1">
                                    <p className="text-sm font-semibold text-amber-800">
                                        Assinatura profissional não configurada
                                    </p>
                                    <p className="mt-0.5 text-xs text-amber-600">
                                        Configure sua assinatura nas configurações antes de gerar o prontuário.
                                    </p>
                                </div>
                                <Link
                                    href="/settings"
                                    className="shrink-0 text-xs font-medium text-amber-700 underline hover:text-amber-900"
                                >
                                    Configurar
                                </Link>
                            </div>
                        )}
                    </div>
                )}

                <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                    <div className="flex items-center justify-between border-b border-zinc-50 px-5 py-4">
                        <div>
                            <h2 className="font-serif text-base font-semibold text-charcoal">Procedimentos</h2>
                            <p className="mt-0.5 text-xs text-zinc-400">
                                Selecione os procedimentos a incluir no documento
                            </p>
                        </div>
                        {procedures.length > 0 && (
                            <button
                                type="button"
                                onClick={() => setSelected(procedures.map((procedure) => procedure.id))}
                                className="text-xs font-medium text-[#C18080] transition-colors hover:text-[#a06060]"
                            >
                                Selecionar todos
                            </button>
                        )}
                    </div>

                    {procedures.length === 0 ? (
                        <div className="px-5 py-8 text-center">
                            <p className="text-sm text-zinc-400">Nenhum procedimento registrado</p>
                        </div>
                    ) : (
                        <div className="divide-y divide-zinc-50">
                            {procedures.map((procedure) => (
                                <label
                                    key={procedure.id}
                                    className="flex cursor-pointer items-center gap-4 px-5 py-4 transition-colors hover:bg-zinc-50"
                                >
                                    <input
                                        type="checkbox"
                                        value={procedure.id}
                                        checked={selected.includes(procedure.id)}
                                        onChange={(event) => toggle(procedure.id, event.target.checked)}
                                        className="size-4 rounded border-zinc-300 text-[#C18080] focus:ring-[#C18080]/30"
                                    />
                                    <div className="min-w-0 flex-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <p className="truncate text-sm font-semibold text-charcoal">
                                                {procedure.title}
                                            </p>
                                            <span
                                                className={cn(
                                                    'rounded-full px-1.5 py-0.5 text-[10px] font-medium',
                                                    categoryTones[procedure.category],
                                                )}
                                            >
                                                {procedure.categoryLabel}
                                            </span>
                                        </div>
                                        <p className="mt-0.5 text-xs text-zinc-400">
                                            {procedure.date}
                                            {procedure.returns > 0 &&
                                                ` · ${procedure.returns} ${procedure.returns === 1 ? 'retorno' : 'retornos'}`}
                                        </p>
                                    </div>
                                </label>
                            ))}
                        </div>
                    )}
                </div>

                {error && <p className="-mt-2 px-1 text-sm text-red-500">{error}</p>}

                <button
                    type="button"
                    onClick={generate}
                    disabled={!ready}
                    className={cn(
                        'w-full rounded-2xl py-3 text-sm font-medium transition-all',
                        ready
                            ? 'bg-[#C18080] text-white hover:bg-[#a06060] active:scale-[0.99]'
                            : 'cursor-not-allowed bg-zinc-100 text-zinc-400',
                    )}
                >
                    <Download aria-hidden="true" className="-mt-0.5 mr-1.5 inline size-4" />
                    Gerar e Baixar Prontuário
                </button>

                <DossierCard patientId={patient.id} />
            </div>
        </AppLayout>
    );
}
