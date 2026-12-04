import { router } from '@inertiajs/react';
import { Camera, LoaderCircle, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';

export type PhotoLabel = 'antes' | 'depois' | 'marcacao' | 'retorno_15d';

export const photoLabels: Record<PhotoLabel, string> = {
    antes: 'Antes',
    depois: 'Depois',
    marcacao: 'Marcação',
    retorno_15d: 'Retorno 15 dias',
};

interface StagedPhoto {
    key: string;
    file: File;
    preview: string;
    label: PhotoLabel;
}

/** The Livewire inline upload panel under a timeline entry. */
export function PhotoUpload({
    patientId,
    procedureId,
    onClose,
}: {
    patientId: number;
    procedureId: number;
    onClose: () => void;
}) {
    const [staged, setStaged] = useState<StagedPhoto[]>([]);
    const [errors, setErrors] = useState<string[]>([]);
    const [saving, setSaving] = useState(false);
    const previews = useRef<string[]>([]);

    useEffect(() => () => previews.current.forEach((url) => URL.revokeObjectURL(url)), []);

    function add(files: FileList | null) {
        const added = Array.from(files ?? []).map((file) => {
            const preview = URL.createObjectURL(file);
            previews.current.push(preview);

            return { key: crypto.randomUUID(), file, preview, label: 'antes' as PhotoLabel };
        });

        setStaged((current) => [...current, ...added]);
        setErrors([]);
    }

    function remove(key: string) {
        setStaged((current) => current.filter((photo) => photo.key !== key));
    }

    function relabel(key: string, label: PhotoLabel) {
        setStaged((current) => current.map((photo) => (photo.key === key ? { ...photo, label } : photo)));
    }

    function save() {
        const form = new FormData();

        staged.forEach((photo) => {
            form.append('photos[]', photo.file);
            form.append('labels[]', photo.label);
        });

        router.post(`/patients/${patientId}/procedures/${procedureId}/photos`, form, {
            preserveScroll: true,
            onStart: () => setSaving(true),
            onFinish: () => setSaving(false),
            onSuccess: onClose,
            onError: (failed) => setErrors([...new Set(Object.values(failed))]),
        });
    }

    return (
        <div data-photo-upload className="space-y-3 border-t border-zinc-50 px-4 py-4">
            <label className="flex cursor-pointer items-center justify-center gap-2 rounded-2xl border-2 border-dashed border-[#DBCAC5] bg-[#FAF5F5] p-4 transition-colors hover:bg-[#F3ECEC]">
                <Camera aria-hidden="true" className="size-5 text-[#C18080]" />
                <span className="text-sm font-medium text-charcoal">Tirar foto / Galeria</span>
                <input
                    type="file"
                    accept="image/*"
                    multiple
                    className="sr-only"
                    onChange={(event) => {
                        add(event.target.files);
                        event.target.value = '';
                    }}
                />
            </label>

            {staged.length > 0 && (
                <div className="grid grid-cols-3 gap-2">
                    {staged.map((photo) => (
                        <div key={photo.key} className="space-y-1">
                            <div className="relative aspect-square overflow-hidden rounded-xl bg-zinc-100">
                                <img src={photo.preview} alt="" className="size-full object-cover" />
                                <button
                                    type="button"
                                    onClick={() => remove(photo.key)}
                                    aria-label="Remover foto"
                                    className="absolute top-1 right-1 flex size-5 items-center justify-center rounded-full bg-black/60 text-white"
                                >
                                    <X aria-hidden="true" className="size-3" />
                                </button>
                            </div>
                            <select
                                value={photo.label}
                                onChange={(event) => relabel(photo.key, event.target.value as PhotoLabel)}
                                aria-label="Rótulo da foto"
                                className="w-full rounded-lg border border-zinc-200 bg-white px-1.5 py-1 text-xs text-zinc-700 focus:ring-1 focus:ring-[#C18080] focus:outline-none"
                            >
                                {Object.entries(photoLabels).map(([value, name]) => (
                                    <option key={value} value={value}>
                                        {name}
                                    </option>
                                ))}
                            </select>
                        </div>
                    ))}
                </div>
            )}

            {errors.map((error) => (
                <p key={error} className="text-sm text-red-600">
                    {error}
                </p>
            ))}

            <div className="flex gap-2">
                {staged.length > 0 && (
                    <button
                        type="button"
                        onClick={save}
                        disabled={saving}
                        className="flex flex-1 items-center justify-center gap-2 rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white disabled:opacity-60"
                    >
                        {saving && <LoaderCircle aria-hidden="true" className="size-4 animate-spin" />}
                        Salvar {staged.length} {staged.length === 1 ? 'foto' : 'fotos'}
                    </button>
                )}
                <button
                    type="button"
                    onClick={onClose}
                    className="rounded-xl bg-zinc-100 px-4 py-2.5 text-sm font-medium text-zinc-500 transition-all active:scale-95"
                >
                    Cancelar
                </button>
            </div>
        </div>
    );
}
