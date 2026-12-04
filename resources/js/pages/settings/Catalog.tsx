import { Link, router, useForm } from '@inertiajs/react';
import { ArrowLeft, ClipboardList, Pencil, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { Field, FieldError, Input, Label, PrimaryButton } from '@/components/form';
import AppLayout from '@/layouts/app';
import { formatMoney } from '@/lib/masks';

interface CatalogItem {
    id: number;
    name: string;
    unit: string;
    price: string;
    priceInput: string;
}

/** The Livewire `settings/service-catalog` page: the services and prices orçamentos start from. */
export default function Catalog({ items }: { items: CatalogItem[] }) {
    const [editingId, setEditingId] = useState<number | null>(null);
    const { data, setData, post, processing, errors, reset } = useForm({ name: '', unit: 'unidade', price: '' });

    function add() {
        post('/settings/catalog', { preserveScroll: true, onSuccess: () => reset() });
    }

    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <div className="flex items-center gap-3">
                    <Link
                        href="/settings"
                        aria-label="Voltar para as configurações"
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </Link>
                    <div>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Catálogo de Serviços</h1>
                        <p className="text-xs text-zinc-400">Gerencie os serviços e preços dos orçamentos visuais</p>
                    </div>
                </div>

                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        add();
                    }}
                    className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
                >
                    <p className="text-sm font-medium text-charcoal">Adicionar serviço</p>
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                        <Field>
                            <Label htmlFor="new-name">Nome do serviço</Label>
                            <Input
                                id="new-name"
                                value={data.name}
                                onChange={(event) => setData('name', event.target.value)}
                                placeholder="Ex.: Botox, Preenchimento Labial"
                                invalid={Boolean(errors.name)}
                            />
                            <FieldError>{errors.name}</FieldError>
                        </Field>
                        <Field>
                            <Label htmlFor="new-unit">Unidade</Label>
                            <Input
                                id="new-unit"
                                value={data.unit}
                                onChange={(event) => setData('unit', event.target.value)}
                                placeholder="ex: ml, unidade, sessão"
                                invalid={Boolean(errors.unit)}
                            />
                            <FieldError>{errors.unit}</FieldError>
                        </Field>
                        <Field>
                            <Label htmlFor="new-price">Preço padrão (R$)</Label>
                            <Input
                                id="new-price"
                                value={data.price}
                                onChange={(event) => setData('price', formatMoney(event.target.value))}
                                placeholder="0,00"
                                inputMode="numeric"
                                invalid={Boolean(errors.price)}
                            />
                            <FieldError>{errors.price}</FieldError>
                        </Field>
                    </div>
                    <PrimaryButton type="submit" disabled={processing} className="px-4 py-2">
                        Adicionar serviço
                    </PrimaryButton>
                </form>

                <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                    {items.length === 0 ? (
                        <div className="py-10 text-center">
                            <ClipboardList aria-hidden="true" className="mx-auto mb-3 size-8 text-zinc-200" />
                            <p className="text-sm text-zinc-400">Nenhum serviço cadastrado.</p>
                            <p className="mt-1 text-xs text-zinc-300">
                                Adicione acima para usar nos orçamentos visuais.
                            </p>
                        </div>
                    ) : (
                        <ul className="divide-y divide-zinc-100">
                            {items.map((item) =>
                                editingId === item.id ? (
                                    <EditRow key={item.id} item={item} onDone={() => setEditingId(null)} />
                                ) : (
                                    <ItemRow key={item.id} item={item} onEdit={() => setEditingId(item.id)} />
                                ),
                            )}
                        </ul>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

function ItemRow({ item, onEdit }: { item: CatalogItem; onEdit: () => void }) {
    function remove() {
        if (window.confirm(`Remover '${item.name}'?`)) {
            router.delete(`/settings/catalog/${item.id}`, { preserveScroll: true });
        }
    }

    return (
        <li data-catalog-item={item.id} className="flex items-center gap-3 px-5 py-3">
            <div className="min-w-0 flex-1">
                <p className="text-sm font-medium text-zinc-800">{item.name}</p>
                <p className="text-xs text-zinc-400">por {item.unit}</p>
            </div>
            <span className="shrink-0 text-sm font-semibold text-[#C18080]">{item.price}</span>
            <div className="flex shrink-0 items-center gap-1">
                <button
                    type="button"
                    onClick={onEdit}
                    aria-label={`Editar ${item.name}`}
                    className="flex size-7 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                >
                    <Pencil aria-hidden="true" className="size-3.5" />
                </button>
                <button
                    type="button"
                    onClick={remove}
                    aria-label={`Remover ${item.name}`}
                    className="flex size-7 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-red-50 hover:text-red-500"
                >
                    <Trash2 aria-hidden="true" className="size-3.5" />
                </button>
            </div>
        </li>
    );
}

function EditRow({ item, onDone }: { item: CatalogItem; onDone: () => void }) {
    const { data, setData, put, processing, errors } = useForm({
        name: item.name,
        unit: item.unit,
        price: item.priceInput,
    });

    function save() {
        put(`/settings/catalog/${item.id}`, { preserveScroll: true, onSuccess: onDone });
    }

    const error = errors.name ?? errors.unit ?? errors.price;

    return (
        <li data-catalog-item={item.id} className="space-y-2 px-5 py-3">
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    save();
                }}
                className="flex items-center gap-3"
            >
                <div className="grid flex-1 grid-cols-3 gap-2">
                    <Input
                        aria-label="Nome do serviço"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        invalid={Boolean(errors.name)}
                        className="h-8 text-sm"
                    />
                    <Input
                        aria-label="Unidade"
                        value={data.unit}
                        onChange={(event) => setData('unit', event.target.value)}
                        invalid={Boolean(errors.unit)}
                        className="h-8 text-sm"
                    />
                    <Input
                        aria-label="Preço padrão (R$)"
                        value={data.price}
                        onChange={(event) => setData('price', formatMoney(event.target.value))}
                        placeholder="0,00"
                        inputMode="numeric"
                        invalid={Boolean(errors.price)}
                        className="h-8 text-sm"
                    />
                </div>
                <div className="flex shrink-0 items-center gap-1">
                    <PrimaryButton type="submit" disabled={processing} className="px-3 py-1.5 text-xs">
                        Salvar
                    </PrimaryButton>
                    <button
                        type="button"
                        onClick={onDone}
                        className="rounded-xl px-3 py-1.5 text-xs font-medium text-zinc-500 hover:bg-zinc-100"
                    >
                        Cancelar
                    </button>
                </div>
            </form>
            <FieldError>{error}</FieldError>
        </li>
    );
}
