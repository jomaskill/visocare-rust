import { ArchiveX } from 'lucide-react';
import PublicPageLayout from '../../layouts/public-page';

export default function Erased() {
    return (
        <PublicPageLayout>
            <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-6 text-center shadow-sm">
                <ArchiveX className="mx-auto size-10 text-zinc-300" aria-hidden="true" />

                <h1 className="text-lg font-semibold text-[#2C2C2C]">Documento eliminado</h1>

                <p className="text-sm leading-relaxed text-zinc-500">
                    Este código pertenceu a um documento que foi eliminado após o cumprimento do prazo legal de guarda.
                    O registro existiu e foi assinado; o arquivo e suas evidências não são mais mantidos.
                </p>

                <p className="text-xs text-zinc-400">Para mais informações sobre o documento, procure a clínica.</p>
            </div>
        </PublicPageLayout>
    );
}
