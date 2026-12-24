import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import type { ComponentType, ReactNode, SVGProps } from 'react';
import { toast } from 'sonner';

import { AppTour, startGlobalTour } from '@/components/app-tour';
import { BugReportDialog } from '@/components/bug-report-dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { Toaster } from '@/components/ui/sonner';
import {
    BookOpenTextIcon,
    BugAntIcon,
    CalendarDaysIcon,
    ChartBarIcon,
    ChevronUpDownIcon,
    ClipboardDocumentListIcon,
    CurrencyDollarIcon,
    DocumentTextIcon,
    LayoutGridIcon,
    PhotoIcon,
    UsersIcon,
} from '../components/icons';

export type NavKey =
    | 'painel'
    | 'agenda'
    | 'pacientes'
    | 'documentos'
    | 'fotos'
    | 'orcamentos'
    | 'relatorios'
    | 'usuarios'
    | 'leads';

interface AuthUser {
    name: string;
    email: string;
    initials: string;
}

interface NavItem {
    key: NavKey;
    label: string;
    icon: ComponentType<SVGProps<SVGSVGElement>>;
    onMobileBar: boolean;
    href?: string;
}

const items: NavItem[] = [
    { key: 'painel', label: 'Painel', icon: LayoutGridIcon, onMobileBar: true, href: '/inicio' },
    { key: 'agenda', label: 'Agenda', icon: CalendarDaysIcon, onMobileBar: true, href: '/agenda' },
    { key: 'pacientes', label: 'Pacientes', icon: UsersIcon, onMobileBar: true, href: '/patients' },
    { key: 'documentos', label: 'Documentos', icon: DocumentTextIcon, onMobileBar: true, href: '/documents' },
    { key: 'fotos', label: 'Fotos', icon: PhotoIcon, onMobileBar: true, href: '/gallery' },
    { key: 'orcamentos', label: 'Orçamentos', icon: CurrencyDollarIcon, onMobileBar: true, href: '/treatment-plans' },
    { key: 'relatorios', label: 'Relatórios', icon: ChartBarIcon, onMobileBar: false, href: '/statistics' },
];

/// The menu links the guided tour points at and walks through.
const tourAnchors: Partial<Record<NavKey, string>> = {
    painel: 'nav-dashboard',
    agenda: 'nav-agenda',
    pacientes: 'nav-patients',
    documentos: 'nav-documents',
    fotos: 'nav-gallery',
    orcamentos: 'nav-budgets',
};

/// Admins run the back office and get none of the professional's screens.
const adminItems: NavItem[] = [
    { key: 'usuarios', label: 'Usuários', icon: UsersIcon, onMobileBar: false, href: '/admin/users' },
    { key: 'leads', label: 'Leads', icon: ClipboardDocumentListIcon, onMobileBar: false, href: '/admin/leads' },
];

const actionClasses =
    'mb-3 flex w-full items-center gap-3 rounded-xl border border-muted-beige bg-rose-quartz px-3 py-2.5 text-sm font-medium text-deep-rose transition-colors hover:bg-zinc-100';

export default function AppLayout({ current, children }: { current: NavKey; children: ReactNode }) {
    const page = usePage<{ auth: AuthUser | null; isAdmin: boolean }>();
    const auth = page.props.auth;
    const isAdmin = page.props.isAdmin;
    const flashed = page.flash.toast;
    const [reporting, setReporting] = useState(false);

    useEffect(() => {
        if (typeof flashed === 'string') {
            toast.success(flashed);
        }
    }, [flashed]);

    return (
        <div data-app-shell className="min-h-screen bg-rose-quartz text-charcoal antialiased lg:flex">
            <aside className="sticky top-0 z-1 hidden h-dvh max-h-dvh w-64 shrink-0 flex-col gap-4 overflow-y-auto overscroll-contain border-e border-zinc-200 bg-white/80 p-4 backdrop-blur-sm lg:flex">
                <div className="flex min-h-10 items-center justify-between gap-2 px-4 py-4">
                    <div className="flex items-center gap-2">
                        <img src="/logo.webp" alt="VisoCare" className="h-10 w-auto" />
                        <BetaLabel />
                    </div>
                </div>

                <nav className="flex min-h-auto flex-col overflow-visible px-2">
                    {(isAdmin ? adminItems : items).map((item) => (
                        <SidebarItem key={item.key} item={item} current={current} />
                    ))}
                </nav>

                <div className="pointer-events-none flex-1" />

                <div className="border-t border-zinc-100 p-4">
                    {!isAdmin && (
                        <>
                            <button
                                type="button"
                                data-app-tour-start
                                onClick={startGlobalTour}
                                className={actionClasses}
                            >
                                <BookOpenTextIcon className="size-4" />
                                <span>Tour guiado</span>
                            </button>

                            <button type="button" onClick={() => setReporting(true)} className={actionClasses}>
                                <BugAntIcon className="size-4" />
                                <span>Relatar um Bug</span>
                            </button>
                        </>
                    )}

                    <UserMenu align="start" isAdmin={isAdmin} onReportBug={() => setReporting(true)}>
                        <button
                            type="button"
                            data-tour="profile-settings"
                            className="flex w-full items-center gap-3 rounded-xl p-2 transition-colors hover:bg-zinc-50"
                        >
                            <Avatar initials={auth?.initials ?? ''} />
                            <div className="min-w-0 flex-1 text-start">
                                <p className="truncate text-sm font-medium text-charcoal">{auth?.name}</p>
                                <p className="truncate text-xs text-zinc-400">{auth?.email}</p>
                            </div>
                            <ChevronUpDownIcon className="size-4 text-zinc-400" />
                        </button>
                    </UserMenu>
                </div>
            </aside>

            <header className="sticky top-0 z-40 flex w-screen items-center justify-between border-b border-zinc-200 bg-rose-quartz/95 px-4 py-2.5 backdrop-blur-sm lg:hidden">
                <div className="flex items-center gap-2">
                    <img src="/logo.webp" alt="VisoCare" className="h-10 w-auto" />
                    <BetaLabel />
                </div>

                <div className="flex items-center gap-1">
                    {!isAdmin && (
                        <button
                            type="button"
                            aria-label="Relatar um Bug"
                            onClick={() => setReporting(true)}
                            className="flex size-9 items-center justify-center rounded-xl border border-muted-beige bg-rose-quartz text-deep-rose transition-colors hover:bg-zinc-100"
                        >
                            <BugAntIcon className="size-5" />
                        </button>
                    )}

                    <UserMenu
                        align="end"
                        isAdmin={isAdmin}
                        withAdminLinks
                        withTour
                        onReportBug={() => setReporting(true)}
                    >
                        <button
                            type="button"
                            data-tour="profile-settings"
                            className="flex items-center gap-3 rounded-xl p-2 transition-colors hover:bg-zinc-50"
                        >
                            <Avatar initials={auth?.initials ?? ''} />
                        </button>
                    </UserMenu>
                </div>
            </header>

            <main className="w-full flex-1 px-2 pt-6 pb-20 lg:px-8 lg:pt-8 lg:pb-6">
                <div className="w-full lg:mx-auto lg:w-[56rem] lg:px-8">{children}</div>
            </main>

            {!isAdmin && (
                <nav className="fixed inset-x-0 bottom-0 z-50 border-t border-zinc-200 bg-white pb-[env(safe-area-inset-bottom,0.5rem)] lg:hidden">
                    <div className="flex items-center justify-around px-2 pt-2 pb-1">
                        {items
                            .filter((item) => item.onMobileBar)
                            .map((item) => (
                                <NavLink
                                    key={item.key}
                                    href={item.href}
                                    data-tour={tourAnchors[item.key]}
                                    aria-current={item.key === current ? 'page' : undefined}
                                    className={`flex min-w-[3.5rem] flex-col items-center gap-0.5 rounded-xl px-3 py-1 transition-colors ${
                                        item.key === current ? 'text-deep-rose' : 'text-zinc-400'
                                    }`}
                                >
                                    <item.icon className="size-6" />
                                    <span className="text-[10px] font-medium">{item.label}</span>
                                </NavLink>
                            ))}
                    </div>
                </nav>
            )}

            {!isAdmin && <AppTour />}

            {!isAdmin && <BugReportDialog open={reporting} onClose={() => setReporting(false)} />}

            <Toaster position="top-center" />
        </div>
    );
}

function UserMenu({
    align,
    isAdmin,
    withAdminLinks = false,
    withTour = false,
    onReportBug,
    children,
}: {
    align: 'start' | 'end';
    isAdmin: boolean;
    withAdminLinks?: boolean;
    withTour?: boolean;
    onReportBug: () => void;
    children: ReactNode;
}) {
    return (
        <DropdownMenu>
            <DropdownMenuTrigger asChild>{children}</DropdownMenuTrigger>
            <DropdownMenuContent align={align} side="top" className="w-56">
                {!isAdmin && (
                    <>
                        {withTour && (
                            <DropdownMenuItem data-app-tour-start onSelect={startGlobalTour}>
                                Tour guiado
                            </DropdownMenuItem>
                        )}
                        <DropdownMenuItem asChild>
                            <Link href="/settings" data-tour="nav-settings">
                                Configurações
                            </Link>
                        </DropdownMenuItem>
                        <DropdownMenuItem asChild>
                            <Link href="/settings/catalog">Catálogo de Serviços</Link>
                        </DropdownMenuItem>
                        <DropdownMenuItem asChild>
                            <Link href="/settings/price-page">Página “Quanto custa”</Link>
                        </DropdownMenuItem>
                        <DropdownMenuItem onSelect={onReportBug}>Relatar um Bug</DropdownMenuItem>
                        <DropdownMenuSeparator />
                    </>
                )}
                {isAdmin && withAdminLinks && (
                    <>
                        {adminItems.map((item) => (
                            <DropdownMenuItem key={item.key} disabled={!item.href} asChild={Boolean(item.href)}>
                                {item.href ? <Link href={item.href}>{item.label}</Link> : item.label}
                            </DropdownMenuItem>
                        ))}
                        <DropdownMenuSeparator />
                    </>
                )}
                <DropdownMenuItem onSelect={() => router.post('/logout')}>Sair</DropdownMenuItem>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}

function SidebarItem({ item, current }: { item: NavItem; current: NavKey }) {
    const active = item.key === current;

    return (
        <NavLink
            href={item.href}
            data-tour={tourAnchors[item.key]}
            aria-current={active ? 'page' : undefined}
            className={`relative my-px flex h-8 w-full items-center gap-3 rounded-lg border px-3 py-0 text-start ${
                active
                    ? 'border-zinc-200 bg-white text-accent-content'
                    : 'border-transparent text-zinc-500 hover:bg-zinc-800/5 hover:text-zinc-800'
            }`}
        >
            <item.icon className="size-4" />
            <div className="flex-1 truncate text-sm font-medium">{item.label}</div>
        </NavLink>
    );
}

/// Screens that aren't ported yet have no href and render as plain text.
function NavLink({
    href,
    children,
    ...props
}: {
    href?: string;
    children: ReactNode;
    className?: string;
    'aria-current'?: 'page';
    'data-tour'?: string;
}) {
    if (!href) {
        return <span {...props}>{children}</span>;
    }

    return (
        <Link href={href} {...props}>
            {children}
        </Link>
    );
}

function BetaLabel() {
    return (
        <span className="inline-flex items-center rounded-full border border-muted-beige bg-rose-quartz px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-deep-rose">
            Beta
        </span>
    );
}

function Avatar({ initials }: { initials: string }) {
    return (
        <span className="relative isolate flex size-8 flex-none items-center justify-center rounded-md bg-zinc-200 text-sm font-medium text-zinc-800 after:absolute after:inset-0 after:rounded-md after:inset-ring-[1px] after:inset-ring-black/7">
            {initials}
        </span>
    );
}
