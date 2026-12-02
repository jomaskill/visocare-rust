import { useForm } from '@inertiajs/react';

import { Field, FieldError, Label, Textarea } from '@/components/form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';

/** The Livewire contact modal: logs that the clinic reached out to a patient. */
export function ContactDialog({ patientId, onClose }: { patientId: number | null; onClose: () => void }) {
    const { data, setData, post, processing, errors, reset, clearErrors } = useForm({ body: '' });

    function close() {
        reset();
        clearErrors();
        onClose();
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        post(`/patients/${patientId}/contacts`, {
            preserveScroll: true,
            onSuccess: close,
        });
    }

    return (
        <Dialog open={patientId !== null} onOpenChange={(open) => !open && close()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-2xl overflow-y-auto rounded-2xl p-3 sm:w-full sm:max-w-2xl sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-4">
                    <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                        Registrar contato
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
