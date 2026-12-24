import { Printer } from 'lucide-react';

import type { ProcedureResult } from '@/components/result-page/procedure-result';

/** What was applied, when and from which lot, for the patient to show any other professional. */
export function InjectablePassport({ procedures }: { procedures: ProcedureResult[] }) {
    const treated = procedures.filter((procedure) => procedure.products.length > 0);

    if (treated.length === 0) {
        return null;
    }

    return (
        <section aria-labelledby="passaporte" className="space-y-3">
            <div className="flex items-center justify-between gap-3">
                <h2 id="passaporte" className="font-serif text-lg font-semibold text-[#2C2C2C]">
                    Passaporte do injetável
                </h2>
                <button
                    type="button"
                    onClick={() => window.print()}
                    className="flex min-h-11 items-center gap-2 rounded-xl px-3 text-sm font-medium text-[#a06060] hover:bg-white print:hidden"
                >
                    <Printer aria-hidden="true" className="size-4" />
                    Imprimir
                </button>
            </div>
            <p className="text-sm text-zinc-600 print:hidden">
                Mostre a outro profissional antes de um novo procedimento.
            </p>

            <ul className="divide-y divide-zinc-100 rounded-2xl border border-zinc-100 bg-white px-5 shadow-sm print:border-0 print:px-0 print:shadow-none">
                {treated.map((procedure) => (
                    <li key={procedure.id} className="space-y-3 py-4 break-inside-avoid">
                        <p className="text-sm font-semibold text-zinc-800">
                            {procedure.date} · {procedure.name}
                        </p>
                        {procedure.products.map((product) => (
                            <dl key={product.id} className="text-sm text-zinc-600">
                                <dt className="font-medium text-zinc-800">
                                    {product.name}
                                    {product.manufacturer && ` (${product.manufacturer})`}
                                </dt>
                                <dd>
                                    {product.amount}
                                    {product.region && `, ${product.region}`}
                                </dd>
                                <dd>
                                    Lote {product.lot}
                                    {product.expiryLabel && ` · validade ${product.expiryLabel}`}
                                </dd>
                            </dl>
                        ))}
                    </li>
                ))}
            </ul>
        </section>
    );
}
