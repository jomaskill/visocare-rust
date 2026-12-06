import { Image, Upload, X } from 'lucide-react';

import { FieldError } from '@/components/form';

interface Props {
    url: string | null;
    error?: string;
    onChoose: (file: File) => void;
    onClear: () => void;
}

/** The optional patient photo a plan is marked on, as the create and edit pages share it. */
export function BackgroundPhoto({ url, error, onChoose, onClear }: Props) {
    function choose(files: FileList | null) {
        const file = files?.[0];

        if (file) {
            onChoose(file);
        }
    }

    return (
        <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <div className="flex items-center justify-between">
                <div>
                    <p className="text-sm font-medium text-charcoal">Foto do paciente</p>
                    <p className="text-xs text-zinc-400">Opcional — será usada como fundo para as marcações</p>
                </div>
                {url && (
                    <button
                        type="button"
                        onClick={onClear}
                        className="flex items-center gap-1 text-xs text-red-400 transition-colors hover:text-red-600"
                    >
                        <X aria-hidden="true" className="size-3.5" />
                        Remover
                    </button>
                )}
            </div>

            {url ? (
                <>
                    <img
                        src={url}
                        alt="Foto do paciente"
                        className="max-h-48 w-full rounded-xl border border-zinc-100 object-cover"
                    />
                    <label className="inline-flex cursor-pointer items-center gap-1.5 text-xs text-[#C18080] hover:underline">
                        <Upload aria-hidden="true" className="size-3.5" />
                        Alterar foto
                        <input
                            type="file"
                            accept="image/*"
                            onChange={(event) => choose(event.target.files)}
                            className="sr-only"
                        />
                    </label>
                </>
            ) : (
                <label className="flex cursor-pointer flex-col items-center justify-center gap-2 rounded-xl border-2 border-dashed border-zinc-200 py-8 transition-colors hover:border-[#C18080]">
                    <Image aria-hidden="true" className="size-8 text-zinc-300" />
                    <span className="text-sm text-zinc-400">Carregar foto do paciente</span>
                    <span className="text-xs text-zinc-300">PNG, JPG até 10MB</span>
                    <input
                        type="file"
                        accept="image/*"
                        onChange={(event) => choose(event.target.files)}
                        className="sr-only"
                    />
                </label>
            )}

            <FieldError>{error}</FieldError>
        </div>
    );
}
