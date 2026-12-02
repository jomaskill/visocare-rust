import AppLayout from '../layouts/app';

interface Props {
    name: string;
}

export default function Dashboard({ name }: Props) {
    return (
        <AppLayout current="painel">
            <div className="px-4 py-6 lg:px-0">
                <h1 className="text-2xl font-semibold text-charcoal">Olá, {name}.</h1>
                <p className="mt-2 text-sm text-zinc-500">
                    Esta é a casca do aplicativo. Painel, agenda, pacientes, documentos, fotos, orçamentos e relatórios
                    entram nas próximas etapas da migração.
                </p>

                <div className="mt-6 rounded-2xl border border-zinc-200 bg-white p-6 shadow-sm">
                    <p className="text-sm text-zinc-500">Conteúdo do painel ainda não portado.</p>
                </div>
            </div>
        </AppLayout>
    );
}
