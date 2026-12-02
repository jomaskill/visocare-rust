import type { ReactNode } from 'react';

const colors = {
    green: 'text-green-800 bg-green-400/20',
    amber: 'text-amber-700 bg-amber-400/25',
    zinc: 'text-zinc-700 bg-zinc-400/20',
    rose: 'text-rose-700 bg-rose-400/20',
} as const;

export function Badge({ color, children }: { color: keyof typeof colors; children: ReactNode }) {
    return (
        <span
            className={`inline-flex items-center rounded-md px-2 py-1 text-xs font-medium whitespace-nowrap ${colors[color]}`}
        >
            {children}
        </span>
    );
}
