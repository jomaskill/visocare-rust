import { Link, router, useForm } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Field, FieldError, Input, Label, Optional, Select } from '@/components/form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';

export interface ProductEntry {
    id: number;
    name: string;
    manufacturer: string | null;
    lot: string;
    /** `AAAA-MM-DD`. */
    expiresOn: string | null;
    /** `31/12/2027`. */
    expiryLabel: string | null;
    amount: string;
    region: string | null;
}

const empty = { name: '', manufacturer: '', lot: '', expires_on: '', amount: '', region: '' };

/** The products used in a procedure, with the lots that make them traceable. */
export function ProcedureProducts({
    patientId,
    procedureId,
    products,
    recent,
}: {
    patientId: number;
    procedureId: number;
    products: ProductEntry[];
    /** The professional's latest products, to repeat without typing the lot again. */
    recent: ProductEntry[];
}) {
    const url = `/patients/${patientId}/procedures/${procedureId}/products`;
    const [open, setOpen] = useState(false);
    const [editing, setEditing] = useState<ProductEntry | null>(null);
    const { data, setData, post, put, processing, errors, clearErrors } = useForm(empty);

    function openWith(product: ProductEntry | null) {
        clearErrors();
        setEditing(product);
        setData(
            product
                ? {
                      name: product.name,
                      manufacturer: product.manufacturer ?? '',
                      lot: product.lot,
                      expires_on: product.expiresOn ?? '',
                      amount: product.amount,
                      region: product.region ?? '',
                  }
                : empty,
        );
        setOpen(true);
    }

    function repeat(id: string) {
        const product = recent.find((candidate) => String(candidate.id) === id);

        if (product) {
            setData((current) => ({
                ...current,
                name: product.name,
                manufacturer: product.manufacturer ?? '',
                lot: product.lot,
                expires_on: product.expiresOn ?? '',
            }));
        }
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();

        const options = { preserveScroll: true, onSuccess: () => setOpen(false) };

        if (editing) {
            put(`${url}/${editing.id}`, options);
        } else {
            post(url, options);
        }
    }

    function remove(product: ProductEntry) {
        if (window.confirm(`Remover ${product.name}, lote ${product.lot}?`)) {
            router.delete(`${url}/${product.id}`, { preserveScroll: true });
        }
    }

    function text(field: 'name' | 'manufacturer' | 'lot' | 'amount' | 'region', label: string, placeholder: string) {
        const id = `product-${field}-${procedureId}`;

        return (
            <Field>
                <Label htmlFor={id}>
                    {label}
                    {(field === 'manufacturer' || field === 'region') && <Optional />}
                </Label>
                <Input
                    id={id}
                    value={data[field]}
                    onChange={(event) => setData(field, event.target.value)}
                    placeholder={placeholder}
                    invalid={!!errors[field]}
                />
                <FieldError>{errors[field]}</FieldError>
            </Field>
        );
    }

    return (
        <div className="space-y-2 border-t border-zinc-50 px-4 py-3">
            <div className="flex items-center justify-between">
                <span className="text-xs font-semibold text-zinc-500">Produtos e lotes</span>
                <button
                    type="button"
                    onClick={() => openWith(null)}
                    className="flex items-center gap-1 text-xs font-medium text-[#C18080] transition-colors hover:text-[#A96A6A]"
                >
                    <Plus aria-hidden="true" className="size-3.5" />
                    Adicionar
                </button>
            </div>

            {products.length === 0 ? (
                <p className="py-1 text-xs text-zinc-400">Nenhum produto registrado</p>
            ) : (
                <ul className="divide-y divide-zinc-100">
                    {products.map((product) => (
                        <li key={product.id} className="flex items-start gap-2 py-2">
                            <div className="min-w-0 flex-1 text-xs text-zinc-500">
                                <p className="font-semibold text-charcoal">
                                    {product.name} · {product.amount}
                                </p>
                                <p>
                                    <Link
                                        href={`/lots?lote=${encodeURIComponent(product.lot)}`}
                                        className="underline underline-offset-2 hover:text-zinc-700"
                                    >
                                        Lote {product.lot}
                                    </Link>
                                    {product.expiryLabel && ` · validade ${product.expiryLabel}`}
                                </p>
                                {product.region && <p>{product.region}</p>}
                            </div>
                            <button
                                type="button"
                                aria-label={`Editar ${product.name}, lote ${product.lot}`}
                                onClick={() => openWith(product)}
                                className="flex size-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-100"
                            >
                                <Pencil aria-hidden="true" className="size-3.5" />
                            </button>
                            <button
                                type="button"
                                aria-label={`Remover ${product.name}, lote ${product.lot}`}
                                onClick={() => remove(product)}
                                className="flex size-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-red-50 hover:text-red-500"
                            >
                                <Trash2 aria-hidden="true" className="size-3.5" />
                            </button>
                        </li>
                    ))}
                </ul>
            )}

            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-md overflow-y-auto rounded-2xl p-4 sm:w-full sm:p-6">
                    <form onSubmit={submit} noValidate className="space-y-4">
                        <DialogTitle className="pe-10 font-serif text-lg font-semibold text-charcoal">
                            {editing ? 'Editar produto' : 'Produto utilizado'}
                        </DialogTitle>

                        {!editing && recent.length > 0 && (
                            <Field>
                                <Label htmlFor={`product-recent-${procedureId}`}>Repetir um produto recente</Label>
                                <Select
                                    id={`product-recent-${procedureId}`}
                                    defaultValue=""
                                    onChange={(event) => repeat(event.target.value)}
                                >
                                    <option value="">Escolher</option>
                                    {recent.map((product) => (
                                        <option key={product.id} value={product.id}>
                                            {product.name} · lote {product.lot}
                                        </option>
                                    ))}
                                </Select>
                            </Field>
                        )}

                        {text('name', 'Produto', 'Nome comercial')}
                        {text('manufacturer', 'Fabricante', 'Laboratório')}
                        <div className="grid grid-cols-2 gap-3">
                            {text('lot', 'Lote', 'C1234AB')}
                            <Field>
                                <Label htmlFor={`product-expiry-${procedureId}`}>
                                    Validade <Optional />
                                </Label>
                                <Input
                                    id={`product-expiry-${procedureId}`}
                                    type="date"
                                    value={data.expires_on}
                                    onChange={(event) => setData('expires_on', event.target.value)}
                                    invalid={!!errors.expires_on}
                                />
                                <FieldError>{errors.expires_on}</FieldError>
                            </Field>
                            {text('amount', 'Quantidade', '20 U')}
                            {text('region', 'Região', 'Glabela')}
                        </div>
                        <p className="text-xs text-zinc-500">
                            O paciente vê estes dados na página Meu Resultado. Registre cada região separadamente.
                        </p>

                        <div className="flex gap-3">
                            <button
                                type="submit"
                                disabled={processing}
                                className="min-h-11 flex-1 rounded-xl bg-[#C18080] text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                            >
                                Salvar
                            </button>
                            <button
                                type="button"
                                onClick={() => setOpen(false)}
                                className="min-h-11 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                            >
                                Cancelar
                            </button>
                        </div>
                    </form>
                </DialogContent>
            </Dialog>
        </div>
    );
}
