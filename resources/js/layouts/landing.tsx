import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

interface Props {
    children: ReactNode;
    stickyCta?: ReactNode;
}

const sections = [
    { href: '/#recursos', label: 'Recursos' },
    { href: '/#como-funciona', label: 'Como funciona' },
    { href: '/#o-que-fica-registrado', label: 'Evidências' },
    { href: '/#perguntas', label: 'Perguntas' },
];

export default function LandingLayout({ children, stickyCta }: Props) {
    const { authenticated, year } = usePage<{ authenticated: boolean; year: number }>().props;

    return (
        <div className="bg-white font-landing text-ink">
            <a
                href="#conteudo"
                className="sr-only focus:not-sr-only focus:fixed focus:top-4 focus:left-4 focus:z-50 focus:rounded-md focus:bg-wine focus:px-4 focus:py-2 focus:text-white"
            >
                Pular para o conteúdo
            </a>

            <header className="mx-auto flex h-18 max-w-7xl items-center justify-between px-5 sm:px-8">
                <Link href="/">
                    <img src="/logo.webp" alt="VisoCare" width={902} height={277} className="h-10 w-auto" />
                </Link>
                <nav aria-label="Principal" className="flex items-center gap-8 text-[0.95rem] font-medium">
                    {sections.map((section) => (
                        <a key={section.href} href={section.href} className="hidden hover:text-rose-deep lg:block">
                            {section.label}
                        </a>
                    ))}
                    <Link
                        href={authenticated ? '/inicio' : '/login'}
                        className="inline-flex min-h-11 items-center rounded-md border border-ink/25 px-4 transition-colors hover:border-ink"
                    >
                        {authenticated ? 'Acessar pacientes' : 'Entrar'}
                    </Link>
                </nav>
            </header>

            <main id="conteudo">{children}</main>

            <footer className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-x-8 gap-y-2 px-5 py-8 text-sm text-ink-muted sm:px-8">
                <p>© {year} VisoCare</p>
                <div className="flex items-center gap-6">
                    <Link href="/privacidade" className="inline-flex min-h-11 items-center hover:text-rose-deep">
                        Política de privacidade
                    </Link>
                    {!authenticated && (
                        <Link href="/login" className="inline-flex min-h-11 items-center hover:text-rose-deep">
                            Entrar
                        </Link>
                    )}
                </div>
            </footer>

            {stickyCta}
        </div>
    );
}
