import { ArrowLeftRight, Images } from 'lucide-react';
import { useState } from 'react';

import { comparisonPair, PhotoComparison, PhotoGallery, type GalleryPhoto } from '@/components/patients/photo-viewer';
import type { ProductEntry } from '@/components/patients/procedure-products';

export interface ProcedureResult {
    id: number;
    name: string;
    date: string;
    photos: GalleryPhoto[];
    products: ProductEntry[];
}

const actionClasses =
    'flex min-h-11 flex-1 items-center justify-center gap-2 rounded-xl bg-[#FAF5F5] text-sm font-medium text-[#a06060] transition-all active:scale-95';

/** One procedure as the patient sees it: when it was done and how it looked before and after. */
export function ProcedureResultCard({ procedure }: { procedure: ProcedureResult }) {
    const [viewing, setViewing] = useState<'gallery' | 'comparison' | null>(null);
    const pair = comparisonPair(procedure.photos);
    const shown = pair ?? procedure.photos.slice(0, 2);

    return (
        <article className="space-y-4 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
            <div>
                <h3 className="font-serif text-base font-semibold text-[#2C2C2C]">{procedure.name}</h3>
                <p className="text-sm text-zinc-500">{procedure.date}</p>
            </div>

            {shown.length > 0 && (
                <>
                    <div className={shown.length === 2 ? 'grid grid-cols-2 gap-2' : ''}>
                        {shown.map((photo, index) => (
                            <figure key={index} className="space-y-1">
                                <img
                                    src={photo.url}
                                    alt={photo.name}
                                    className="aspect-[3/4] w-full rounded-xl bg-zinc-100 object-cover"
                                />
                                <figcaption className="text-center text-xs text-zinc-500">{photo.name}</figcaption>
                            </figure>
                        ))}
                    </div>

                    <div className="flex gap-2">
                        {pair && (
                            <button type="button" onClick={() => setViewing('comparison')} className={actionClasses}>
                                <ArrowLeftRight aria-hidden="true" className="size-4" />
                                Comparar
                            </button>
                        )}
                        <button type="button" onClick={() => setViewing('gallery')} className={actionClasses}>
                            <Images aria-hidden="true" className="size-4" />
                            Ver fotos
                        </button>
                    </div>
                </>
            )}

            {viewing === 'comparison' && pair && (
                <PhotoComparison
                    before={pair[0]}
                    after={pair[1]}
                    onGallery={() => setViewing('gallery')}
                    onClose={() => setViewing(null)}
                />
            )}
            {viewing === 'gallery' && <PhotoGallery photos={procedure.photos} onClose={() => setViewing(null)} />}
        </article>
    );
}
