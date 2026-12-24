import { FolderDown } from 'lucide-react';

/** One tap for the whole file, unlike the prontuário, which picks procedures. */
export function DossierCard({ patientId }: { patientId: number }) {
    return (
        <section className="space-y-3 rounded-2xl border border-zinc-100 bg-white px-5 py-4 shadow-sm">
            <div>
                <h2 className="font-serif text-base font-semibold text-charcoal">Dossiê completo</h2>
                <p className="mt-0.5 text-sm text-zinc-500">
                    Prontuário, documentos assinados com os dados de cada assinatura e todas as fotos em um único
                    arquivo ZIP. Use quando precisar entregar o histórico a um advogado ou ao conselho.
                </p>
            </div>
            <a
                href={`/patients/${patientId}/dossier`}
                className="flex min-h-11 items-center justify-center gap-2 rounded-xl border border-[#C18080] px-4 text-sm font-medium text-[#A15F5F] transition-all hover:bg-[#FAF5F5] active:scale-[0.99]"
            >
                <FolderDown aria-hidden="true" className="size-4" />
                Baixar dossiê
            </a>
            <p className="text-xs text-zinc-500">Contém dados de saúde. Pode levar alguns segundos para começar.</p>
        </section>
    );
}
