import { Link } from '@inertiajs/react';

import { WhatsAppIcon } from '@/components/icons';

export interface WaitingEntry {
    id: number;
    name: string;
    /** The person's record, when they already have one. */
    href: string | null;
    /** What they asked for, a line each. */
    details: string[];
    askedOn: string | null;
    note: string | null;
    whatsappUrl: string | null;
    actionLabel: string;
    onAction: () => void;
    onDismiss: () => void;
}

/** People waiting on the professional's answer, inside the dashboard's "Pendências". */
export function WaitingList({ title, entries }: { title: string; entries: WaitingEntry[] }) {
    if (entries.length === 0) {
        return null;
    }

    return (
        <div data-waiting-list={title} className="border-b border-zinc-100 p-4">
            <h3 className="text-sm font-semibold text-charcoal">
                {title} ({entries.length})
            </h3>

            <ul className="divide-y divide-zinc-100">
                {entries.map((entry) => (
                    <li key={entry.id} className="space-y-3 py-4 last:pb-0">
                        <div className="min-w-0">
                            {entry.href ? (
                                <Link href={entry.href} className="text-sm font-semibold text-charcoal hover:underline">
                                    {entry.name}
                                </Link>
                            ) : (
                                <p className="text-sm font-semibold text-charcoal">{entry.name}</p>
                            )}
                            {entry.details.map((detail) => (
                                <p key={detail} className="text-xs text-zinc-500">
                                    {detail}
                                </p>
                            ))}
                            {entry.askedOn && <p className="text-xs text-zinc-400">Pediu em {entry.askedOn}</p>}
                            {entry.note && (
                                <p className="mt-2 text-sm break-words whitespace-pre-line text-zinc-600">
                                    {entry.note}
                                </p>
                            )}
                        </div>

                        <div className="flex flex-wrap gap-2">
                            <button
                                type="button"
                                onClick={entry.onAction}
                                className="min-h-11 rounded-xl bg-[#C18080] px-5 text-sm font-medium text-white transition-all active:scale-95"
                            >
                                {entry.actionLabel}
                            </button>
                            {entry.whatsappUrl && (
                                <a
                                    href={entry.whatsappUrl}
                                    target="_blank"
                                    rel="noopener"
                                    className="inline-flex min-h-11 items-center gap-2 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95"
                                >
                                    <WhatsAppIcon className="size-4 text-emerald-600" />
                                    WhatsApp
                                </a>
                            )}
                            <button
                                type="button"
                                onClick={entry.onDismiss}
                                className="min-h-11 rounded-xl px-4 text-sm font-medium text-zinc-500 transition-colors hover:bg-zinc-100"
                            >
                                Dispensar
                            </button>
                        </div>
                    </li>
                ))}
            </ul>
        </div>
    );
}
