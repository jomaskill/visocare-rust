import { Link, router } from '@inertiajs/react';

interface Props {
    name: string;
}

export default function Dashboard({ name }: Props) {
    return (
        <div className="flex min-h-svh flex-col">
            <header className="px-4 py-4 sm:px-6">
                <div className="mx-auto flex max-w-6xl items-center justify-between">
                    <Link href="/">
                        <img src="/logo.webp" alt="VisoCare" width={902} height={277} className="h-8 w-auto" />
                    </Link>
                    <button
                        type="button"
                        onClick={() => router.post('/logout')}
                        className="inline-flex min-h-11 items-center rounded-full px-4 text-sm font-medium text-ink hover:text-rose-deep"
                    >
                        Sair
                    </button>
                </div>
            </header>

            <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-12 sm:px-6">
                <h1 className="text-2xl font-bold text-ink sm:text-3xl">Olá, {name}.</h1>
                <p className="mt-3 max-w-prose text-base leading-relaxed text-ink-muted">
                    Pacientes, agenda, procedimentos e documentos ainda não foram portados para esta versão. Esta tela
                    existe para que o login tenha um destino.
                </p>
            </main>
        </div>
    );
}
