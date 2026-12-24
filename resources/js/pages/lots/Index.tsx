import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { Field, Input, Label } from '@/components/form';
import { WhatsAppIcon } from '@/components/icons';
import AppLayout from '@/layouts/app';

interface Recipient {
    id: number;
    patientId: number;
    patientName: string;
    archived: boolean;
    product: string;
    lot: string;
    amount: string;
    region: string | null;
    date: string;
    whatsappUrl: string | null;
}

interface Props {
    lot: string;
    /** `null` until a lot is searched. */
    recipients: Recipient[] | null;
}

/** Finds everyone who received a lot, for when it is recalled. */
export default function Index({ lot, recipients }: Props) {
    const [term, setTerm] = useState(lot);
    const patients = new Set(recipients?.map((recipient) => recipient.patientId)).size;

    function search(event: React.FormEvent) {
        event.preventDefault();
        router.get('/lots', { lote: term }, { preserveState: true });
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-5 pb-6">
                <div>
                    <h1 className="font-serif text-2xl font-semibold text-charcoal">Rastrear lote</h1>
                    <p className="mt-0.5 text-sm text-zinc-500">Encontre todos os pacientes que receberam um lote.</p>
                </div>

                <form onSubmit={search} className="flex items-end gap-3">
                    <div className="flex-1">
                        <Field>
                            <Label htmlFor="lot">Lote</Label>
                            <Input
                                id="lot"
                                type="search"
                                value={term}
                                onChange={(event) => setTerm(event.target.value)}
                                placeholder="C1234AB"
                            />
                        </Field>
                    </div>
                    <button
                        type="submit"
                        className="h-10 rounded-xl bg-[#C18080] px-5 text-sm font-medium text-white transition-all active:scale-95"
                    >
                        Buscar
                    </button>
                </form>

                {recipients !== null && (
                    <section aria-live="polite" className="space-y-3">
                        <p className="text-sm text-zinc-600">
                            {recipients.length === 0
                                ? `Nenhum registro com o lote ${lot}. Só aparecem produtos registrados no procedimento.`
                                : `${patients} ${patients === 1 ? 'paciente recebeu' : 'pacientes receberam'} este lote.`}
                        </p>

                        {recipients.length > 0 && (
                            <ul className="divide-y divide-zinc-100 rounded-2xl border border-zinc-100 bg-white px-4 shadow-sm">
                                {recipients.map((recipient) => (
                                    <li key={recipient.id} className="flex items-center gap-3 py-3">
                                        <div className="min-w-0 flex-1">
                                            {recipient.archived ? (
                                                <p className="text-sm font-semibold text-charcoal">
                                                    {recipient.patientName} (arquivado)
                                                </p>
                                            ) : (
                                                <Link
                                                    href={`/patients/${recipient.patientId}`}
                                                    className="text-sm font-semibold text-charcoal hover:underline"
                                                >
                                                    {recipient.patientName}
                                                </Link>
                                            )}
                                            <p className="text-xs text-zinc-500">
                                                {recipient.date} · {recipient.product} · {recipient.amount}
                                                {recipient.region && ` · ${recipient.region}`}
                                            </p>
                                            <p className="text-xs text-zinc-500">Lote {recipient.lot}</p>
                                        </div>
                                        {recipient.whatsappUrl && (
                                            <a
                                                href={recipient.whatsappUrl}
                                                target="_blank"
                                                rel="noopener"
                                                aria-label={`Conversar com ${recipient.patientName} no WhatsApp`}
                                                className="flex size-11 items-center justify-center rounded-xl bg-zinc-100 text-emerald-600"
                                            >
                                                <WhatsAppIcon className="size-5" />
                                            </a>
                                        )}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </section>
                )}
            </div>
        </AppLayout>
    );
}
