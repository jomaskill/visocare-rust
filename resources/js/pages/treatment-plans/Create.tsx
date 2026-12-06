import { Link, router } from '@inertiajs/react';
import { ArrowLeft, Check, Info } from 'lucide-react';
import { useEffect, useState } from 'react';

import { Field, FieldError, Input, Label } from '@/components/form';
import { BackgroundPhoto } from '@/components/treatment-plans/background-photo';
import { type CatalogItem, FaceMarkingPad } from '@/components/treatment-plans/face-marking-pad';
import AppLayout from '@/layouts/app';
import type { Marker } from '@/lib/face-marking';

interface Props {
    patient: { id: number; name: string };
    defaultTitle: string;
    catalog: CatalogItem[];
    phaseColors: { phase: number; color: string }[];
    textColors: string[];
    inks: string[];
}

type Errors = Partial<Record<'title' | 'background_photo' | 'markers', string>>;

/** The Livewire `treatment-plans.create` page. */
export default function Create({ patient, defaultTitle, catalog, phaseColors, textColors, inks }: Props) {
    const [title, setTitle] = useState(defaultTitle);
    const [photo, setPhoto] = useState<File | null>(null);
    const [photoUrl, setPhotoUrl] = useState<string | null>(null);
    const [markers, setMarkers] = useState<Marker[]>([]);
    const [errors, setErrors] = useState<Errors>({});
    const [processing, setProcessing] = useState(false);

    useEffect(() => () => void (photoUrl && URL.revokeObjectURL(photoUrl)), [photoUrl]);

    function choosePhoto(file: File) {
        setPhoto(file);
        setPhotoUrl(URL.createObjectURL(file));
    }

    function clearPhoto() {
        setPhoto(null);
        setPhotoUrl(null);
    }

    function save() {
        const form = new FormData();

        form.append('patient_id', String(patient.id));
        form.append('title', title);
        form.append('markers', JSON.stringify(markers));

        if (photo) {
            form.append('background_photo', photo);
        }

        router.post('/treatment-plans', form, {
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: (failed) => setErrors(failed as Errors),
        });
    }

    return (
        <AppLayout current="orcamentos">
            <div className="mx-auto max-w-2xl space-y-6 pb-10">
                <div className="flex items-center gap-3">
                    <Link
                        href={`/patients/${patient.id}`}
                        aria-label="Voltar"
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </Link>
                    <div>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Novo Orçamento Visual</h1>
                        <p className="text-xs text-zinc-400">{patient.name}</p>
                    </div>
                </div>

                <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <Field>
                        <Label htmlFor="title">Título do orçamento</Label>
                        <Input
                            id="title"
                            value={title}
                            onChange={(event) => setTitle(event.target.value)}
                            placeholder="Ex.: Plano de Tratamento Facial"
                            invalid={!!errors.title}
                        />
                        <FieldError>{errors.title}</FieldError>
                    </Field>
                </div>

                <BackgroundPhoto
                    url={photoUrl}
                    error={errors.background_photo}
                    onChoose={choosePhoto}
                    onClear={clearPhoto}
                />

                <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <FaceMarkingPad
                        markers={markers}
                        onChange={setMarkers}
                        defaultBackgroundUrl="/face-draw.webp"
                        photoUrl={photoUrl}
                        catalog={catalog}
                        phaseColors={Object.fromEntries(phaseColors.map(({ phase, color }) => [phase, color]))}
                        textColors={textColors}
                        inks={inks}
                    />
                    <FieldError>{errors.markers}</FieldError>
                </div>

                {catalog.length === 0 && (
                    <div className="flex items-start gap-3 rounded-2xl border border-amber-200 bg-amber-50 px-4 py-3">
                        <Info aria-hidden="true" className="mt-0.5 size-5 shrink-0 text-amber-500" />
                        <div>
                            <p className="text-sm font-medium text-amber-800">Catálogo vazio</p>
                            <p className="mt-0.5 text-xs text-amber-600">
                                <Link href="/settings/catalog" className="underline">
                                    Adicione serviços ao catálogo
                                </Link>{' '}
                                para agilizar a montagem dos orçamentos.
                            </p>
                        </div>
                    </div>
                )}

                <div className="flex gap-3">
                    <Link
                        href={`/patients/${patient.id}`}
                        className="flex flex-1 items-center justify-center gap-2 rounded-2xl border border-zinc-200 py-3 text-sm font-medium text-zinc-500 transition-all hover:bg-zinc-50"
                    >
                        Cancelar
                    </Link>
                    <button
                        type="button"
                        onClick={save}
                        disabled={processing}
                        className="flex flex-1 items-center justify-center gap-2 rounded-2xl bg-[#C18080] py-3 text-sm font-medium text-white shadow-sm transition-all active:scale-95 disabled:opacity-60"
                    >
                        <Check aria-hidden="true" className="size-4" />
                        Salvar orçamento
                    </button>
                </div>
            </div>
        </AppLayout>
    );
}
