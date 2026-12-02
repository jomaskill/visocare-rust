import type { ReactNode } from 'react';

const DEFAULT_CAPTION = 'Ilustração — sem dados de paciente';

/** iOS-style status bar so every mockup reads as a real phone screen. */
export function ScreenChrome({ title }: { title?: string }) {
    return (
        <>
            <div className="flex h-9 items-end justify-between px-5 pb-1 text-[0.75rem] font-semibold text-ink">
                <span className="tabular-nums">9:41</span>
                <span className="flex items-center gap-1" aria-hidden="true">
                    <svg width="15" height="10" viewBox="0 0 15 10" fill="currentColor">
                        <rect x="0" y="6" width="2.5" height="4" rx=".6" />
                        <rect x="4" y="4" width="2.5" height="6" rx=".6" />
                        <rect x="8" y="2" width="2.5" height="8" rx=".6" />
                        <rect x="12" y="0" width="2.5" height="10" rx=".6" />
                    </svg>
                    <svg
                        width="13"
                        height="10"
                        viewBox="0 0 13 10"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="1.4"
                        strokeLinecap="round"
                    >
                        <path d="M1 3.5a8 8 0 0 1 11 0" />
                        <path d="M3.3 5.8a4.8 4.8 0 0 1 6.4 0" />
                        <path d="M5.6 8.1a1.6 1.6 0 0 1 1.8 0" />
                    </svg>
                    <svg width="22" height="10" viewBox="0 0 22 10" fill="none" stroke="currentColor">
                        <rect x=".5" y=".5" width="18" height="9" rx="2.2" />
                        <rect x="2" y="2" width="15" height="6" rx="1" fill="currentColor" stroke="none" />
                        <path d="M20.5 3.5v3" strokeLinecap="round" />
                    </svg>
                </span>
            </div>

            {title && (
                <div className="flex items-center gap-2 border-b border-ink/5 bg-white px-3 py-2 text-[0.8rem]">
                    <svg
                        width="14"
                        height="14"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2.2"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        className="text-rose-deep"
                        aria-hidden="true"
                    >
                        <path d="m15 5-7 7 7 7" />
                    </svg>
                    <span className="font-semibold text-ink">{title}</span>
                </div>
            )}
        </>
    );
}

interface MockupFrameProps {
    label: string;
    caption?: string;
    screenTitle?: string;
    className?: string;
    children: ReactNode;
}

export function MockupFrame({
    label,
    caption = DEFAULT_CAPTION,
    screenTitle,
    className = '',
    children,
}: MockupFrameProps) {
    return (
        <figure className={`mx-auto w-full max-w-[17.5rem] ${className}`}>
            <div className="relative">
                <span
                    aria-hidden="true"
                    className="absolute -left-[3px] top-[5.5rem] h-6 w-[3px] rounded-l-sm bg-[#4a4a4e]"
                />
                <span
                    aria-hidden="true"
                    className="absolute -left-[3px] top-[8.25rem] h-10 w-[3px] rounded-l-sm bg-[#4a4a4e]"
                />
                <span
                    aria-hidden="true"
                    className="absolute -left-[3px] top-[11.5rem] h-10 w-[3px] rounded-l-sm bg-[#4a4a4e]"
                />
                <span
                    aria-hidden="true"
                    className="absolute -right-[3px] top-[9.5rem] h-14 w-[3px] rounded-r-sm bg-[#4a4a4e]"
                />

                <div className="rounded-[3.1rem] bg-linear-to-b from-[#5a5a5f] via-[#2f2f33] to-[#4a4a4e] p-[3px] shadow-[0_35px_60px_-20px_rgba(28,22,20,0.55)]">
                    <div className="rounded-[2.9rem] bg-[#0b0b0c] p-[9px]">
                        <div
                            role="img"
                            aria-label={label}
                            className="relative aspect-[9/19.5] overflow-hidden rounded-[2.35rem] bg-ivory"
                        >
                            <div aria-hidden="true" className="flex h-full flex-col">
                                <span className="absolute left-1/2 top-2.5 z-10 h-[1.55rem] w-[5.75rem] -translate-x-1/2 rounded-full bg-[#0b0b0c]" />

                                <ScreenChrome title={screenTitle} />

                                <div className="flex-1 overflow-hidden">{children}</div>

                                <span className="absolute bottom-1.5 left-1/2 h-1 w-[34%] -translate-x-1/2 rounded-full bg-ink/60" />
                            </div>
                        </div>
                    </div>
                </div>
            </div>
            <figcaption className="mt-4 text-center text-xs text-ink-muted">{caption}</figcaption>
        </figure>
    );
}

type BandTone = 'light' | 'soft' | 'dark';

interface BandProps {
    id: string;
    tone?: BandTone;
    reveal?: boolean;
    labelledBy: string;
    children: ReactNode;
}

const bandTones: Record<BandTone, string> = {
    light: 'bg-ivory text-ink',
    soft: 'bg-ivory-deep text-ink',
    dark: 'relative overflow-hidden bg-ink text-ivory',
};

export function Band({ id, tone = 'light', reveal = false, labelledBy, children }: BandProps) {
    return (
        <section id={id} aria-labelledby={labelledBy} className={`${bandTones[tone]} py-16 sm:py-24`}>
            {tone === 'dark' && (
                <div
                    aria-hidden="true"
                    className="pointer-events-none absolute inset-x-0 top-0 -z-0 size-[60vw] rounded-full bg-radial from-rose/20 to-transparent blur-3xl"
                />
            )}

            <div className={`relative z-10 mx-auto w-full max-w-6xl px-5${reveal ? ' reveal' : ''}`}>{children}</div>
        </section>
    );
}

interface BentoTileProps {
    title: string;
    body: string;
    mockupLabel: string;
    screenTitle?: string;
    variant?: 'default' | 'feature';
    caption?: string;
    className?: string;
    children: ReactNode;
}

export function BentoTile({
    title,
    body,
    mockupLabel,
    screenTitle,
    variant = 'default',
    caption = DEFAULT_CAPTION,
    className = '',
    children,
}: BentoTileProps) {
    if (variant === 'feature') {
        return (
            <article
                className={`flex h-full flex-col gap-8 rounded-3xl bg-white p-6 ring-1 ring-ink/5 shadow-sm sm:p-8 lg:grid lg:grid-cols-[1fr_auto] lg:items-center lg:gap-16 lg:px-12 ${className}`}
            >
                <div>
                    <h3 className="text-xl font-semibold text-ink sm:text-2xl">{title}</h3>
                    <p className="mt-3 text-base leading-relaxed text-ink-muted">{body}</p>
                </div>

                <MockupFrame
                    label={mockupLabel}
                    caption={caption}
                    screenTitle={screenTitle}
                    className="max-w-[15.5rem] lg:max-w-[17rem] lg:mr-8"
                >
                    {children}
                </MockupFrame>
            </article>
        );
    }

    return (
        <article
            className={`flex h-full flex-col gap-3 rounded-3xl bg-white p-5 ring-1 ring-ink/5 shadow-sm ${className}`}
        >
            <h3 className="text-base font-semibold text-ink">{title}</h3>
            <p className="text-sm leading-relaxed text-ink-muted">{body}</p>

            <figure className="mt-auto pt-2">
                <div
                    role="img"
                    aria-label={mockupLabel}
                    className="overflow-hidden rounded-[1.4rem] bg-ivory ring-1 ring-ink/10 shadow-[inset_0_1px_0_rgba(255,255,255,0.8),0_10px_30px_-18px_rgba(28,22,20,0.5)]"
                >
                    <div aria-hidden="true">
                        <ScreenChrome title={screenTitle} />
                        {children}
                    </div>
                </div>
                <figcaption className="mt-2 text-center text-xs text-ink-muted">{caption}</figcaption>
            </figure>
        </article>
    );
}
