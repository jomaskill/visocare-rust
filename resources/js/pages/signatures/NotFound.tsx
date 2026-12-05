import { CircleHelp } from 'lucide-react';
import PublicPageLayout from '../../layouts/public-page';

export default function NotFound() {
    return (
        <PublicPageLayout>
            <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-6 text-center shadow-sm">
                <CircleHelp className="mx-auto size-10 text-zinc-300" aria-hidden="true" />

                <h1 className="text-lg font-semibold text-[#2C2C2C]">Documento não encontrado</h1>

                <p className="text-sm text-zinc-500">
                    Não localizamos nenhum documento com esse código de verificação. Confira se o código foi digitado
                    exatamente como aparece no rodapé do documento.
                </p>
            </div>
        </PublicPageLayout>
    );
}
