import { useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { Field, FieldError, Label, Textarea } from '@/components/form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';

export interface ContactTarget {
    patientId: number;
    contact?: { id: number; body: string };
}

/** The Livewire contact modal: logs a new contact, or rewrites one already logged. */
export function ContactDialog({ target, onClose }: { target: ContactTarget | null; onClose: () => void }) {
    const { data, setData, post, put, processing, errors, reset, clearErrors } = useForm({ body: '' });
    const editing = target?.contact;

    useEffect(() => {
        if (target) {
            setData('body', target.contact?.body ?? '');
        }
    }, [target]);

    function close() {
        reset();
        clearErrors();
        onClose();
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        if (!target) {
            return;
        }

        const options = { preserveScroll: true, onSuccess: close };

        if (editing) {
            put(`/patients/${target.patientId}/contacts/${editing.id}`, options);
        } else {
            post(`/patients/${target.patientId}/contacts`, options);
        }
    }

    return (
        <Dialog open={target !== null} onOpenChange={(open) => !open && close()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-2xl overflow-y-auto rounded-2xl p-3 sm:w-full sm:max-w-2xl sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-4">
                    <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                        {editing ? 'Editar contato' : 'Registrar contato'}
                    </DialogTitle>

                    <Field>
                        <Label htmlFor="contact-body">O que aconteceu</Label>
                        <Textarea
                            id="contact-body"
                            value={data.body}
                            onChange={(event) => setData('body', event.target.value)}
                            placeholder="Ex.: Liguei para confirmar o retorno; pediu para remarcar para a semana que vem."
                            rows={4}
                            invalid={!!errors.body}
                            autoFocus
                        />
                        <FieldError>{errors.body}</FieldError>
                    </Field>

                    <div className="flex gap-3 pt-1">
                        <button
                            type="submit"
                            disabled={processing}
                            className="min-h-11 flex-1 rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                        >
                            Salvar
                        </button>
                        <button
                            type="button"
                            onClick={close}
                            className="min-h-11 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                        >
                            Cancelar
                        </button>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}
