import { router, useForm } from '@inertiajs/react';
import { EllipsisVertical, Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Field, FieldError, Input, Label, Optional, Textarea } from '@/components/form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';

export interface ReturnEntry {
    id: number;
    date: string;
    returnDate: string;
    notes: string | null;
}

/** The Livewire `procedures.returns` panel at the foot of each timeline entry. */
export function ProcedureReturns({
    patientId,
    procedureId,
    returns,
    today,
}: {
    patientId: number;
    procedureId: number;
    returns: ReturnEntry[];
    today: string;
}) {
    const url = `/patients/${patientId}/procedures/${procedureId}/returns`;
    const [open, setOpen] = useState(false);
    const [editing, setEditing] = useState<ReturnEntry | null>(null);
    const [deleting, setDeleting] = useState<ReturnEntry | null>(null);
    const [removing, setRemoving] = useState(false);
    const { data, setData, post, put, processing, errors, reset, clearErrors } = useForm({
        return_date: '',
        notes: '',
    });

    function openWith(visit: ReturnEntry | null) {
        clearErrors();
        setEditing(visit);
        setData({ return_date: visit?.returnDate ?? today, notes: visit?.notes ?? '' });
        setOpen(true);
    }

    function close() {
        setOpen(false);
        setEditing(null);
        reset();
        clearErrors();
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        const options = { preserveScroll: true, onSuccess: close };

        if (editing) {
            put(`${url}/${editing.id}`, options);
        } else {
            post(url, options);
        }
    }

    function remove() {
        if (!deleting) {
            return;
        }

        router.delete(`${url}/${deleting.id}`, {
            preserveScroll: true,
            onStart: () => setRemoving(true),
            onFinish: () => {
                setRemoving(false);
                setDeleting(null);
            },
        });
    }

    return (
        <div className="space-y-2 border-t border-zinc-50 px-4 py-3">
            <div className="flex items-center justify-between">
                <span className="text-xs font-semibold tracking-wide text-zinc-500 uppercase">Retornos</span>
                <button
                    type="button"
                    onClick={() => openWith(null)}
                    className="flex items-center gap-1 text-xs font-medium text-[#C18080] transition-colors hover:text-[#A96A6A]"
                >
                    <Plus aria-hidden="true" className="size-3.5" />
                    Adicionar
                </button>
            </div>

            {returns.length === 0 ? (
                <p className="py-1 text-xs text-zinc-400">Nenhum retorno registrado</p>
            ) : (
                <ul className="space-y-2">
                    {returns.map((visit) => (
                        <li
                            key={visit.id}
                            className="flex items-start gap-2 rounded-xl border border-zinc-100 bg-zinc-50 px-2 py-1.5"
                        >
                            <div className="mt-1.5 size-1.5 shrink-0 rounded-full bg-[#C18080]" />
                            <div className="min-w-0 flex-1">
                                <p className="text-xs font-semibold text-charcoal">{visit.date}</p>
                                {visit.notes && (
                                    <p className="mt-0.5 line-clamp-2 text-xs leading-relaxed text-zinc-500">
                                        {visit.notes}
                                    </p>
                                )}
                            </div>
                            <DropdownMenu>
                                <DropdownMenuTrigger asChild>
                                    <button
                                        type="button"
                                        aria-label={`Ações do retorno de ${visit.date}`}
                                        className="flex size-6 shrink-0 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-200"
                                    >
                                        <EllipsisVertical aria-hidden="true" className="size-3.5" />
                                    </button>
                                </DropdownMenuTrigger>
                                <DropdownMenuContent align="end">
                                    <DropdownMenuItem onSelect={() => openWith(visit)}>
                                        <Pencil aria-hidden="true" />
                                        Editar
                                    </DropdownMenuItem>
                                    <DropdownMenuSeparator />
                                    <DropdownMenuItem variant="destructive" onSelect={() => setDeleting(visit)}>
                                        <Trash2 aria-hidden="true" />
                                        Excluir
                                    </DropdownMenuItem>
                                </DropdownMenuContent>
                            </DropdownMenu>
                        </li>
                    ))}
                </ul>
            )}

            <Dialog open={open} onOpenChange={(next) => !next && close()}>
                <DialogContent className="w-[calc(100%-1rem)] max-w-md rounded-2xl p-3 sm:w-full sm:p-6">
                    <form onSubmit={submit} noValidate className="space-y-5">
                        <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                            {editing ? 'Editar Retorno' : 'Novo Retorno'}
                        </DialogTitle>

                        <Field>
                            <Label htmlFor={`return-date-${procedureId}`}>Data do retorno</Label>
                            <Input
                                id={`return-date-${procedureId}`}
                                type="date"
                                value={data.return_date}
                                onChange={(event) => setData('return_date', event.target.value)}
                                invalid={!!errors.return_date}
                            />
                            <FieldError>{errors.return_date}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor={`return-notes-${procedureId}`}>
                                Observações <Optional />
                            </Label>
                            <Textarea
                                id={`return-notes-${procedureId}`}
                                value={data.notes}
                                onChange={(event) => setData('notes', event.target.value)}
                                placeholder="Ex.: Aplicou mais 4U no lado esquerdo…"
                                rows={3}
                                invalid={!!errors.notes}
                            />
                            <FieldError>{errors.notes}</FieldError>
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

            <Dialog open={deleting !== null} onOpenChange={(next) => !next && setDeleting(null)}>
                <DialogContent className="w-[calc(100%-1rem)] max-w-sm rounded-2xl p-3 sm:w-full sm:p-6">
                    <div className="space-y-4">
                        <div className="mx-auto flex size-12 items-center justify-center rounded-full bg-red-50">
                            <Trash2 aria-hidden="true" className="size-6 text-red-500" />
                        </div>
                        <div className="text-center">
                            <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                Excluir Retorno?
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
