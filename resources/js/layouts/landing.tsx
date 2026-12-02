import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    children: ReactNode;
    stickyCta?: ReactNode;
}

export default function LandingLayout({ children, stickyCta }: Props) {
    const { authenticated, year } = usePage<{ authenticated: boolean; year: number }>().props;

    return (
        <>
            <a
                href="#conteudo"
                className="sr-only focus:not-sr-only focus:fixed focus:top-4 focus:left-4 focus:z-50 focus:rounded-full focus:bg-rose-deep focus:px-4 focus:py-2 focus:text-white"
            >
                Pular para o conteúdo
            </a>

            <header className="px-4 py-4 sm:px-6">
                <div className="mx-auto flex max-w-6xl items-center justify-between">
                    <Link href="/">
                        <img src="/logo.webp" alt="VisoCare" width={902} height={277} className="h-8 w-auto" />
                    </Link>
                    <nav>
                        <Link
                            href={authenticated ? '/inicio' : '/login'}
                            className="inline-flex min-h-11 items-center rounded-full px-4 text-sm font-medium text-ink hover:text-rose-deep"
                        >
                            {authenticated ? 'Acessar pacientes' : 'Entrar'}
                        </Link>
                    </nav>
                </div>
            </header>

            <main id="conteudo">{children}</main>

            <footer className="border-t border-rose-soft px-4 py-8 sm:px-6">
                <div className="mx-auto flex max-w-6xl flex-col items-center gap-2 text-center text-sm text-ink-muted sm:flex-row sm:justify-between sm:text-left">
                    <p>VisoCare</p>
                    <p>© {year} VisoCare</p>
                    <div className="flex items-center gap-4">
                        <Link href="/privacidade" className="inline-flex min-h-11 items-center hover:text-rose-deep">
                            Política de privacidade
                        </Link>
                        {!authenticated && (
                            <Link href="/login" className="inline-flex min-h-11 items-center hover:text-rose-deep">
                                Entrar
                            </Link>
                        )}
                    </div>
                </div>
            </footer>

            {stickyCta}
        </>
    );
}
