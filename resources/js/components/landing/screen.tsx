import type { ReactNode } from 'react';

interface Props {
    title?: string;
    label: string;
    className?: string;
    children: ReactNode;
}

/** An illustrated app screen, exposed to assistive technology as one labelled image. */
export default function Screen({ title, label, className = '', children }: Props) {
    return (
        <div role="img" aria-label={label} className={`w-full overflow-hidden rounded-lg bg-ivory ${className}`}>
            <div aria-hidden="true">
                {title && (
                    <p className="border-b border-ink/10 bg-white px-4 py-3 text-sm font-semibold text-ink">{title}</p>
                )}
                {children}
            </div>
        </div>
    );
}
