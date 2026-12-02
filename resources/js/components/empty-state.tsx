import type { ComponentType, ReactNode, SVGProps } from 'react';

/**
 * The Livewire app's `x-empty-state`: a soft card with an icon tile, an
 * eyebrow, a serif title and an optional call to action.
 */
export function EmptyState({
    icon: Icon,
    eyebrow,
    title,
    description,
    children,
}: {
    icon: ComponentType<SVGProps<SVGSVGElement>>;
    eyebrow: string;
    title: string;
    description: string;
    children?: ReactNode;
}) {
    return (
        <section
            data-empty-state
            className="relative isolate overflow-hidden rounded-[1.75rem] border border-[#E8DAD7] bg-gradient-to-b from-white to-[#FBF7F6] px-6 py-10 text-center shadow-[0_22px_60px_-38px_rgba(79,45,45,0.45)] sm:px-10 sm:py-12"
        >
            <div className="pointer-events-none absolute -top-16 -right-14 size-40 rounded-full bg-[#FAF5F5]" />
            <div className="pointer-events-none absolute -bottom-16 -left-12 size-32 rounded-full bg-[#F3E8E6]/70" />

            <div className="relative mx-auto flex max-w-md flex-col items-center">
                <div className="flex size-16 items-center justify-center rounded-[1.35rem] border border-white bg-gradient-to-br from-white to-[#F3E8E6] text-[#8F5757] shadow-[0_12px_30px_-18px_rgba(143,87,87,0.65)] ring-1 ring-[#DBCAC5]/70">
                    <Icon aria-hidden="true" className="size-7" />
                </div>

                <p className="mt-5 text-[11px] font-semibold tracking-[0.2em] text-[#A77575] uppercase">{eyebrow}</p>
                <h2 className="mt-2 font-serif text-xl font-semibold tracking-[-0.01em] text-charcoal sm:text-2xl">
                    {title}
                </h2>
                <p className="mt-2 text-sm leading-6 text-zinc-500">{description}</p>

                {children && (
                    <div className="mt-6 flex flex-wrap items-center justify-center gap-2" data-empty-state-action>
                        {children}
                    </div>
                )}
            </div>
        </section>
    );
}

export const emptyStateActionClasses =
    'inline-flex min-h-11 items-center gap-2 rounded-xl bg-[#8F5757] px-5 py-2.5 text-sm font-semibold text-white shadow-sm transition-all hover:bg-[#7D4B4B] focus-visible:ring-2 focus-visible:ring-[#8F5757]/35 focus-visible:ring-offset-2 focus-visible:outline-none active:scale-[0.98]';
