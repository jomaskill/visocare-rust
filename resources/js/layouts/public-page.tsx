import type { ReactNode } from 'react';

interface Props {
    children: ReactNode;
    /** Room for a full A4 document rather than a phone column. */
    wide?: boolean;
}

/** Link-shared patient documents: a logo, the content and nothing to click away to. */
export default function PublicPageLayout({ children, wide = false }: Props) {
    return (
        <div className="min-h-screen bg-[#FAF5F5] text-[#2C2C2C] antialiased">
            <header className="sticky top-0 z-40 flex items-center justify-center border-b border-zinc-100 bg-white/90 px-4 py-3 backdrop-blur-sm">
                <img src="/logo.webp" alt="VisoCare" width={902} height={277} className="h-8 w-auto" />
            </header>

            <main className={`mx-auto ${wide ? 'max-w-4xl' : 'max-w-2xl'} px-4 py-6 pb-16`}>{children}</main>
        </div>
    );
}
