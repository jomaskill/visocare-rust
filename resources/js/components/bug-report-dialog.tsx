import { router, useForm } from '@inertiajs/react';
import { LoaderCircle, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';

import { BugAntIcon } from '@/components/icons';
import { Field, FieldError, Label, PrimaryButton, Textarea } from '@/components/form';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

interface Report {
    id: number;
    description: string;
    createdAt: string | null;
}

/** The Livewire "Relatar um Bug" modal: a description, an optional screenshot and the reporter's latest reports. */
export function BugReportDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
    const { data, setData, post, processing, errors, clearErrors } = useForm<{
        description: string;
        photo: File | null;
        page: string;
    }>({ description: '', photo: null, page: '' });
    const [reports, setReports] = useState<Report[]>([]);

    async function loadReports() {
        const response = await fetch('/bug-reports', { headers: { Accept: 'application/json' } });

        if (response.ok) {
            setReports(await response.json());
        }
    }

    useEffect(() => {
        if (open) {
            setData({ description: '', photo: null, page: window.location.pathname });
            clearErrors();
            void loadReports();
        }
    }, [open]);

    function submit(event: React.FormEvent) {
        event.preventDefault();

        post('/bug-reports', { preserveScroll: true, preserveState: true, onSuccess: onClose });
    }

    function destroy(report: Report) {
        if (!window.confirm('Excluir este relato?')) {
            return;
        }

        router.delete(`/bug-reports/${report.id}`, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => void loadReports(),
        });
    }

    return (
        <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-lg overflow-y-auto rounded-2xl p-3 sm:w-full sm:p-6">
                <form onSubmit={submit} noValidate className="space-y-4">
                    <div>
                        <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                            Relatar um Bug
                        </DialogTitle>
                        <DialogDescription className="text-sm text-zinc-500">
                            Descreva o que aconteceu. Uma captura de tela ajuda bastante.
                        </DialogDescription>
                    </div>

                    <Field>
                        <Label htmlFor="bug-report-description">Descrição</Label>
                        <Textarea
                            id="bug-report-description"
                            value={data.description}
                            onChange={(event) => setData('description', event.target.value)}
                            placeholder="Conte o que você estava fazendo e o que deu errado..."
                            rows={4}
                            invalid={!!errors.description}
                        />
                        <FieldError>{errors.description}</FieldError>
                    </Field>

                    <Field>
                        <Label>Foto da tela (opcional)</Label>
                        <label className="flex cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-zinc-200 py-6 transition-colors hover:border-[#C18080]">
                            <BugAntIcon className="size-7 text-zinc-300" />
                            {data.photo ? (
                                <span className="text-sm text-[#8A4B4B]">Imagem selecionada</span>
                            ) : (
                                <>
                                    <span className="text-sm text-zinc-400">Enviar uma captura de tela</span>
                                    <span className="text-xs text-zinc-300">PNG, JPG ou WEBP até 5MB</span>
                                </>
                            )}
                            <input
                                type="file"
                                accept="image/*"
                                className="sr-only"
                                onChange={(event) => setData('photo', event.target.files?.[0] ?? null)}
                            />
                        </label>
                        <FieldError>{errors.photo}</FieldError>
                    </Field>

                    <div className="flex justify-end gap-2 pt-2">
                        <button
                            type="button"
                            onClick={onClose}
                            className="rounded-xl px-4 py-2.5 text-sm font-medium text-zinc-600 transition-colors hover:bg-zinc-100"
                        >
                            Cancelar
                        </button>
                        <PrimaryButton type="submit" disabled={processing} className="flex items-center gap-2">
                            {processing && <LoaderCircle className="size-4 animate-spin" />}
                            Relatar
                        </PrimaryButton>
                    </div>

                    {reports.length > 0 && (
                        <div className="border-t border-zinc-100 pt-4">
                            <h3 className="text-sm font-medium text-zinc-800">Meus relatos</h3>
                            <ul className="mt-2 space-y-1">
                                {reports.map((report) => (
                                    <li key={report.id} className="flex items-start justify-between gap-2">
                                        <div className="min-w-0">
                                            <p className="truncate text-sm text-zinc-600">{report.description}</p>
                                            <p className="text-xs text-zinc-400">{report.createdAt}</p>
                                        </div>
                                        <button
                                            type="button"
                                            aria-label="Excluir relato"
                                            onClick={() => destroy(report)}
                                            className="flex size-8 shrink-0 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-800/5 hover:text-zinc-800"
                                        >
                                            <Trash2 className="size-4" />
                                        </button>
                                    </li>
                                ))}
                            </ul>
                        </div>
                    )}
                </form>
            </DialogContent>
        </Dialog>
    );
}
