import { router, useForm } from '@inertiajs/react';
import { ArrowLeft, Camera, Maximize2, Trash2, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

import { Field, FieldError, Input, Label, Select, Textarea } from '@/components/form';
import { photoLabels, type PhotoLabel } from '@/components/patients/photo-upload';
import { comparisonPair, PhotoComparison, PhotoGallery, type GalleryPhoto } from '@/components/patients/photo-viewer';
import { FaceMarkingPad } from '@/components/treatment-plans/face-marking-pad';
import AppLayout from '@/layouts/app';
import { type Marker, serializeForWire } from '@/lib/face-marking';
import { formatMoney } from '@/lib/masks';
import { cn } from '@/lib/utils';

interface Choice {
    value: string;
    label: string;
}

interface StoredPhoto extends GalleryPhoto {
    id: number;
}

interface Props {
    patient: { id: number; name: string };
    procedure: {
        id: number;
        title: string;
        category: string;
        procedure_date: string;
        price: string;
        payment_method: string | null;
        paid: boolean;
        description: string;
    };
    photos: StoredPhoto[];
    /** The stored objects, or the old raster drawing as a single image object. */
    markers: Marker[];
    categories: Choice[];
    paymentMethods: Choice[];
    inks: string[];
}

interface StagedPhoto {
    key: string;
    file: File;
    preview: string;
    label: PhotoLabel;
}

const photoTones: Record<PhotoLabel, string> = {
    antes: 'bg-slate-100 text-slate-700',
    depois: 'bg-emerald-100 text-emerald-700',
    marcacao: 'bg-violet-100 text-violet-700',
    retorno_15d: 'bg-sky-100 text-sky-700',
};

const card = 'space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm';

/** The Livewire `procedures.edit` page. */
export default function Edit({
    patient,
    procedure,
    photos,
    markers: storedMarkers,
    categories,
    paymentMethods,
    inks,
}: Props) {
    const [staged, setStaged] = useState<StagedPhoto[]>([]);
    const [markers, setMarkers] = useState<Marker[]>(storedMarkers);
    const [processing, setProcessing] = useState(false);
    const [viewing, setViewing] = useState<'gallery' | 'comparison' | null>(null);
    const previews = useRef<string[]>([]);
    const { data, setData, errors, setError, clearErrors } = useForm({
        title: procedure.title,
        category: procedure.category,
        procedure_date: procedure.procedure_date,
        price: procedure.price,
        payment_method: procedure.payment_method ?? '',
        paid: procedure.paid,
        description: procedure.description,
    });

    const pair = comparisonPair(photos);
    const groups = (Object.keys(photoLabels) as PhotoLabel[])
        .map((label) => ({ label, photos: photos.filter((photo) => photo.label === label) }))
        .filter((group) => group.photos.length > 0);

    useEffect(() => () => previews.current.forEach((url) => URL.revokeObjectURL(url)), []);

    function stage(files: FileList | null) {
        const added = Array.from(files ?? []).map((file) => {
            const preview = URL.createObjectURL(file);
            previews.current.push(preview);

            return { key: crypto.randomUUID(), file, preview, label: 'retorno_15d' as PhotoLabel };
        });

        setStaged((current) => [...current, ...added]);
    }

    function removeStored(photo: StoredPhoto) {
        if (!window.confirm('Remover esta foto permanentemente?')) {
            return;
        }

        router.delete(`/patients/${patient.id}/procedures/${procedure.id}/photos/${photo.id}`, {
            preserveScroll: true,
        });
    }

    function save() {
        const form = new FormData();

        Object.entries(data).forEach(([field, value]) => {
            form.append(field, typeof value === 'boolean' ? (value ? '1' : '0') : value);
        });

        form.append('markers', JSON.stringify(serializeForWire(markers)));

        staged.forEach((photo) => {
            form.append('photos[]', photo.file);
            form.append('labels[]', photo.label);
        });

        clearErrors();
        router.put(`/patients/${patient.id}/procedures/${procedure.id}`, form, {
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: (failed) => setError(failed as Partial<Record<keyof typeof data, string>>),
        });
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-5 pb-6">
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
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Editar Procedimento</h1>
                    </div>
                </div>

                {pair && (
                    <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <div className="flex items-center justify-between">
                            <h2 className="font-serif text-base font-semibold text-charcoal">Antes & Depois</h2>
                            <button
                                type="button"
                                onClick={() => setViewing('comparison')}
                                className="flex items-center gap-1 text-xs font-medium text-[#C18080] transition-colors hover:text-[#A96A6A]"
                            >
                                <Maximize2 aria-hidden="true" className="size-3.5" />
                                Ampliar
                            </button>
                        </div>
                        <div className="grid grid-cols-2 gap-2">
                            {pair.map((photo, side) => (
                                <div key={photo.url} className="space-y-1">
                                    <span
                                        className={cn(
                                            'text-[10px] font-medium tracking-wide uppercase',
                                            side === 0 ? 'text-slate-500' : 'text-emerald-600',
                                        )}
                                    >
                                        {photo.name}
                                    </span>
                                    <div className="aspect-square overflow-hidden rounded-xl bg-zinc-100">
                                        <img
                                            src={photo.url}
                                            alt={photo.name}
                                            loading="lazy"
                                            className="size-full object-cover"
                                        />
                                    </div>
                                </div>
                            ))}
                        </div>
                    </div>
                )}

                <div>
                    <FaceMarkingPad
                        markers={markers}
                        onChange={setMarkers}
                        defaultBackgroundUrl="/face-draw.webp"
                        services={false}
                        textColors={inks}
                        inks={inks}
                    />
                    <FieldError>{(errors as Record<string, string>).markers}</FieldError>
                </div>

                {groups.length > 0 && (
                    <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                        <h2 className="font-serif text-base font-semibold text-charcoal">Fotos existentes</h2>
                        {groups.map((group) => (
                            <div key={group.label} className="space-y-2">
                                <span
                                    className={`inline-block rounded-full px-2 py-0.5 text-xs font-medium ${photoTones[group.label]}`}
                                >
                                    {photoLabels[group.label]}
                                </span>
                                <div className="grid grid-cols-4 gap-1.5">
                                    {group.photos.map((photo) => (
                                        <div
                                            key={photo.id}
                                            className="group relative aspect-square overflow-hidden rounded-xl bg-zinc-100"
                                        >
                                            <button
                                                type="button"
                                                onClick={() => setViewing('gallery')}
                                                aria-label="Ver foto"
                                                className="absolute inset-0 z-10"
                                            />
                                            <img
                                                src={photo.url}
                                                alt={photo.name}
                                                loading="lazy"
                                                className="size-full object-cover"
                                            />
                                            <button
                                                type="button"
                                                onClick={() => removeStored(photo)}
                                                aria-label="Remover"
                                                className="absolute top-1 right-1 z-20 flex size-6 items-center justify-center rounded-full bg-black/60 text-white opacity-0 transition-opacity group-hover:opacity-100 hover:bg-red-500 focus-visible:opacity-100"
                                            >
                                                <Trash2 aria-hidden="true" className="size-3.5" />
                                            </button>
                                        </div>
                                    ))}
                                </div>
                            </div>
                        ))}
                    </div>
                )}

                <div className={card}>
                    <h2 className="font-serif text-base font-semibold text-charcoal">Adicionar Fotos</h2>

                    <label className="flex cursor-pointer flex-col items-center justify-center gap-3 rounded-2xl border-2 border-dashed border-[#DBCAC5] bg-[#FAF5F5] p-6 transition-colors hover:bg-[#F3ECEC] active:scale-[0.98]">
                        <span className="flex size-12 items-center justify-center rounded-full border border-[#DBCAC5] bg-white">
                            <Camera aria-hidden="true" className="size-6 text-[#C18080]" />
                        </span>
                        <span className="text-center">
                            <span className="block text-sm font-medium text-charcoal">Adicionar fotos de retorno</span>
                            <span className="mt-0.5 block text-xs text-zinc-400">
                                Câmera ou galeria · Max 20MB cada
                            </span>
                        </span>
                        <input
                            type="file"
                            accept="image/*"
                            multiple
                            className="sr-only"
                            onChange={(event) => {
                                stage(event.target.files);
                                event.target.value = '';
                            }}
                        />
                    </label>

                    <FieldError>{(errors as Record<string, string>).photos}</FieldError>

                    {staged.length > 0 && (
                        <div className="grid grid-cols-2 gap-3">
                            {staged.map((photo) => (
                                <div key={photo.key} className="space-y-2">
                                    <div className="relative aspect-square overflow-hidden rounded-xl bg-zinc-100">
                                        <img src={photo.preview} alt="Foto" className="size-full object-cover" />
                                        <button
                                            type="button"
                                            onClick={() =>
                                                setStaged((current) => current.filter((item) => item.key !== photo.key))
                                            }
                                            aria-label="Remover foto"
                                            className="absolute top-1.5 right-1.5 flex size-6 items-center justify-center rounded-full bg-black/50 text-white transition-colors hover:bg-black/70"
                                        >
                                            <X aria-hidden="true" className="size-3.5" />
                                        </button>
                                    </div>
                                    <Select
                                        aria-label="Rótulo da foto"
                                        value={photo.label}
                                        onChange={(event) =>
                                            setStaged((current) =>
                                                current.map((item) =>
                                                    item.key === photo.key
                                                        ? { ...item, label: event.target.value as PhotoLabel }
                                                        : item,
                                                ),
                                            )
                                        }
                                    >
                                        {Object.entries(photoLabels).map(([value, name]) => (
                                            <option key={value} value={value}>
                                                {name}
                                            </option>
                                        ))}
                                    </Select>
                                </div>
                            ))}
                        </div>
                    )}
                </div>

                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        save();
                    }}
                    className="space-y-5"
                >
                    <div className={card}>
                        <h2 className="font-serif text-base font-semibold text-charcoal">Informações</h2>

                        <Field>
                            <Label htmlFor="title">Título do procedimento</Label>
                            <Input
                                id="title"
                                value={data.title}
                                onChange={(event) => setData('title', event.target.value)}
                                invalid={!!errors.title}
                                required
                            />
                            <FieldError>{errors.title}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="category">Categoria</Label>
                            <Select
                                id="category"
                                value={data.category}
                                onChange={(event) => setData('category', event.target.value)}
                                invalid={!!errors.category}
                            >
                                {categories.map((category) => (
                                    <option key={category.value} value={category.value}>
                                        {category.label}
                                    </option>
                                ))}
                            </Select>
                            <FieldError>{errors.category}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="procedure_date">Data</Label>
                            <Input
                                id="procedure_date"
                                type="date"
                                value={data.procedure_date}
                                onChange={(event) => setData('procedure_date', event.target.value)}
                                invalid={!!errors.procedure_date}
                                required
                            />
                            <FieldError>{errors.procedure_date}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="price">Valor (R$)</Label>
                            <Input
                                id="price"
                                value={data.price}
                                onChange={(event) => setData('price', formatMoney(event.target.value))}
                                placeholder="0,00"
                                inputMode="numeric"
                                autoComplete="off"
                                invalid={!!errors.price}
                            />
                            <FieldError>{errors.price}</FieldError>
                        </Field>

                        <Field>
                            <Label htmlFor="payment_method">Forma de pagamento</Label>
                            <Select
                                id="payment_method"
                                value={data.payment_method}
                                onChange={(event) => setData('payment_method', event.target.value)}
                                invalid={!!errors.payment_method}
                            >
                                <option value="">Não informado</option>
                                {paymentMethods.map((method) => (
                                    <option key={method.value} value={method.value}>
                                        {method.label}
                                    </option>
                                ))}
                            </Select>
                            <FieldError>{errors.payment_method}</FieldError>
                        </Field>

                        <label className="flex items-center justify-between gap-3">
                            <span className="text-sm font-medium text-zinc-800">Pagamento recebido</span>
                            <button
                                type="button"
                                role="switch"
                                aria-checked={data.paid}
                                onClick={() => setData('paid', !data.paid)}
                                className={cn(
                                    'relative inline-flex h-5 w-8 min-w-8 items-center rounded-full transition',
                                    data.paid ? 'bg-[#C18080]' : 'bg-zinc-800/15',
                                )}
                            >
                                <span
                                    className={cn(
                                        'size-3.5 rounded-full bg-white transition',
                                        data.paid ? 'translate-x-[0.9375rem]' : 'translate-x-[0.1875rem]',
                                    )}
                                />
                            </button>
                        </label>

                        <Field>
                            <Label htmlFor="description">Observações</Label>
                            <Textarea
                                id="description"
                                value={data.description}
                                onChange={(event) => setData('description', event.target.value)}
                                rows={3}
                                invalid={!!errors.description}
                            />
                            <FieldError>{errors.description}</FieldError>
                        </Field>
                    </div>

                    <button
                        type="submit"
                        disabled={processing}
                        className="w-full rounded-2xl bg-[#C18080] py-3.5 text-base font-medium text-white shadow-sm transition-all active:scale-95 disabled:opacity-60"
                    >
                        Salvar Alterações
                    </button>
                </form>

                {viewing === 'comparison' && pair ? (
                    <PhotoComparison
                        before={pair[0]}
                        after={pair[1]}
                        onGallery={() => setViewing('gallery')}
                        onClose={() => setViewing(null)}
                    />
                ) : (
                    viewing === 'gallery' && <PhotoGallery photos={photos} onClose={() => setViewing(null)} />
                )}
            </div>
        </AppLayout>
    );
}
