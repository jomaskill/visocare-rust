import { router } from '@inertiajs/react';
import { MessagesSquare, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { EmptyState } from '@/components/empty-state';
import { ContactDialog, type ContactTarget } from '@/components/patients/contact-dialog';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';

export interface ContactEntry {
    id: number;
    body: string;
    loggedAt: string | null;
}

/** The Livewire `patients.contacts` panel on the patient page. */
export function ContactHistory({ patientId, contacts }: { patientId: number; contacts: ContactEntry[] }) {
    const [target, setTarget] = useState<ContactTarget | null>(null);
    const [deleting, setDeleting] = useState<ContactEntry | null>(null);
    const [removing, setRemoving] = useState(false);

    function remove() {
        if (!deleting) {
            return;
        }

        router.delete(`/patients/${patientId}/contacts/${deleting.id}`, {
            preserveScroll: true,
            onStart: () => setRemoving(true),
            onFinish: () => {
                setRemoving(false);
                setDeleting(null);
            },
        });
    }

    return (
        <div data-patient-contacts className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
            <div className="flex flex-wrap items-start justify-between gap-3 p-4 pb-3">
                <div className="min-w-0">
                    <h2 className="font-serif font-semibold text-charcoal">Histórico de contato</h2>
                    <p className="mt-0.5 text-xs text-zinc-400">
                        Cada contato guarda o texto e o momento em que foi salvo.
                    </p>
                </div>
                <button
                    type="button"
                    onClick={() => setTarget({ patientId })}
                    className="inline-flex min-h-11 items-center gap-1.5 rounded-xl bg-[#8F5757] px-4 text-sm font-semibold text-white shadow-sm transition-all hover:bg-[#7D4B4B] focus-visible:ring-2 focus-visible:ring-[#8F5757]/35 focus-visible:ring-offset-2 focus-visible:outline-none active:scale-[0.98]"
                >
                    <Plus aria-hidden="true" className="size-4" />
                    Registrar contato
                </button>
            </div>

            {contacts.length === 0 ? (
                <div className="px-4 pb-4">
                    <EmptyState
                        icon={MessagesSquare}
                        eyebrow="Histórico de contato"
                        title="Nenhum contato registrado ainda"
                        description="Quando falar com este paciente, registre o contato: o texto fica guardado com a data e a hora em que foi salvo."
                    />
                </div>
            ) : (
                <ul className="divide-y divide-zinc-50 border-t border-zinc-50">
                    {contacts.map((contact) => (
                        <li key={contact.id} className="flex items-start gap-2 px-4 py-3">
                            <div className="min-w-0 flex-1">
                                <p className="text-xs font-semibold text-[#8F5757] tabular-nums">{contact.loggedAt}</p>
                                <p className="mt-1 text-sm leading-relaxed whitespace-pre-line text-zinc-600">
                                    {contact.body}
                                </p>
                            </div>
                            <div className="flex shrink-0 items-center gap-0.5">
                                <button
                                    type="button"
                                    onClick={() => setTarget({ patientId, contact })}
                                    aria-label={`Editar contato de ${contact.loggedAt}`}
                                    className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100"
                                >
                                    <Pencil aria-hidden="true" className="size-4" />
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setDeleting(contact)}
                                    aria-label={`Excluir contato de ${contact.loggedAt}`}
                                    className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100"
                                >
                                    <Trash2 aria-hidden="true" className="size-4" />
                                </button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            <ContactDialog target={target} onClose={() => setTarget(null)} />

            <Dialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
                <DialogContent className="w-[calc(100%-1rem)] max-w-sm rounded-2xl p-3 sm:w-full sm:p-6">
                    <div className="space-y-4">
                        <div className="mx-auto flex size-12 items-center justify-center rounded-full bg-red-50">
                            <Trash2 aria-hidden="true" className="size-6 text-red-500" />
                        </div>
                        <div className="text-center">
                            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                Excluir Contato?
                            </DialogTitle>
                            <p className="mt-1 text-sm text-zinc-500">Esta ação não pode ser desfeita.</p>
                        </div>
                        <div className="flex gap-3 pt-2">
                            <button
                                type="button"
                                onClick={remove}
                                disabled={removing}
                                className="min-h-11 flex-1 rounded-xl bg-red-500 text-sm font-medium text-white disabled:opacity-60"
                            >
                                Excluir
                            </button>
                            <button
                                type="button"
                                onClick={() => setDeleting(null)}
                                className="min-h-11 flex-1 rounded-xl bg-zinc-100 text-sm font-medium text-zinc-600"
                            >
                                Cancelar
                            </button>
                        </div>
                    </div>
                </DialogContent>
            </Dialog>
        </div>
    );
}
