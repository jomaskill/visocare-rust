/**
 * The two ways a clinic sends a signing link: copy it, or hand it to WhatsApp.
 *
 * The link is a bearer credential for a clinical document, so it never sits
 * in the page. The share buttons hold the document and, once one is known,
 * the issuance's ulid; the URL exists in the browser only as the answer to
 * the server call a tap makes.
 *
 * Two ways to ask, decided by what the page knows:
 *
 * - Issuance known: ask for the link that is good now, which is the same one
 *   while it works and a replacement only once time has run out.
 * - Document only: ask for the document's link, which issues one on this very
 *   tap when none is live. A pending document needs no "generate" step.
 */

export type SigningLink = { ulid: string; url: string };

export type DeliveryChannel = 'copy' | 'whatsapp';

export type SigningLinkServer = {
    forIssuance(ulid: string): Promise<SigningLink | null>;
    forDocument(): Promise<SigningLink | null>;
    delivered(ulid: string, channel: DeliveryChannel): void;
};

export type SigningLinkNotices = {
    copied(): void;
    /** The link was cancelled, or the patient already signed through it. */
    unavailable(): void;
    /** The device refused, or the server could not answer: worth trying again. */
    failed(): void;
};

type BrowserTab = { opener: unknown; location: unknown; close(): void };

export type BrowserEnvironment = {
    readonly clipboard: Clipboard | undefined;
    readonly ClipboardItem: typeof ClipboardItem | undefined;
    open(url: string, target: string): BrowserTab | null;
    assign(href: string): void;
    readonly document: Document | undefined;
};

/** The browser pieces a tap uses, read lazily so tests can inject their own. */
export function browserEnvironment(): BrowserEnvironment {
    return {
        get clipboard() {
            return globalThis.navigator?.clipboard;
        },
        get ClipboardItem() {
            return globalThis.ClipboardItem;
        },
        open(url, target) {
            return globalThis.window?.open(url, target) ?? null;
        },
        assign(href) {
            globalThis.window.location.href = href;
        },
        get document() {
            return globalThis.document;
        },
    };
}

/**
 * The DDD and number WhatsApp can reach, or null. Numbers are stored as the
 * professional typed them, so a leading 55 is dropped only when the number
 * is too long to be a DDD starting with 55.
 */
export function whatsappDigits(phone: string | null | undefined): string | null {
    const digits = (phone ?? '').replace(/\D/g, '');
    const national = digits.startsWith('55') && digits.length > 11 ? digits.slice(2) : digits;

    return national.length === 10 || national.length === 11 ? national : null;
}

/** The fixed sentence a WhatsApp send opens with; only the URL is appended. */
export function shareMessagePrefix(label: string): string {
    return `Olá! Segue o link para assinar o documento ${label}: `;
}

export type SigningLinkShareOptions = {
    issuance?: string | null;
    phone?: string | null;
    messagePrefix: string;
    server: SigningLinkServer;
    notices: SigningLinkNotices;
};

export function signingLinkShare(options: SigningLinkShareOptions, env: BrowserEnvironment = browserEnvironment()) {
    const { server, notices } = options;
    let issuance = options.issuance ?? null;

    // Shared by every tap until the server answers, so a double tap on a
    // document with no link makes one call and can never mint two links.
    let inFlight: Promise<SigningLink | null> | null = null;

    function resolve(): Promise<SigningLink | null> {
        if (inFlight) {
            return inFlight;
        }

        const asking = issuance ? server.forIssuance(issuance) : server.forDocument();

        inFlight = asking
            .then((link) => {
                if (!link) {
                    notices.unavailable();

                    // A consumed or revoked link must not wedge the button: the
                    // next tap asks the document route, which refuses a signed
                    // document on its own.
                    issuance = null;

                    return null;
                }

                issuance = link.ulid;

                return link;
            })
            .finally(() => {
                inFlight = null;
            });

        return inFlight;
    }

    function copied(ulid: string) {
        server.delivered(ulid, 'copy');
        notices.copied();
    }

    function write(link: SigningLink): Promise<void> | void {
        const clipboard = env.clipboard;

        if (clipboard?.writeText) {
            return clipboard.writeText(link.url).then(
                () => copied(link.ulid),
                () => notices.failed(),
            );
        }

        const doc = env.document;

        if (!doc) {
            notices.failed();

            return;
        }

        const textarea = doc.createElement('textarea');
        textarea.value = link.url;
        textarea.setAttribute('readonly', '');
        textarea.style.position = 'fixed';
        textarea.style.opacity = '0';
        doc.body.appendChild(textarea);
        textarea.select();
        doc.execCommand('copy');
        textarea.remove();
        copied(link.ulid);
    }

    function copy(): Promise<void> {
        let resolved: SigningLink | null = null;
        let refused = false;
        const resolving = resolve().then(
            (link) => {
                resolved = link;

                return link;
            },
            (error: unknown) => {
                refused = true;
                throw error;
            },
        );

        const clipboard = env.clipboard;
        const Item = env.ClipboardItem;

        // Safari drops clipboard permission once the tap's own task ends, so
        // the text is handed over inside the tap as a promise and settled when
        // the server answers. A missing link has already been announced.
        if (Item && clipboard?.write) {
            return clipboard
                .write([
                    new Item({
                        'text/plain': resolving.then((link) => {
                            if (!link) {
                                throw new Error('Nenhum link disponível');
                            }

                            return new Blob([link.url], { type: 'text/plain' });
                        }),
                    }),
                ])
                .then(() => {
                    if (resolved) {
                        copied((resolved as SigningLink).ulid);
                    }
                })
                .catch(() => {
                    if (resolved || refused) {
                        notices.failed();
                    }
                });
        }

        return resolving.then((link) => (link ? write(link) : undefined)).catch(() => notices.failed());
    }

    function whatsapp(): Promise<void> {
        // Claimed now, addressed later: a window opened after the server
        // answers is no longer part of the tap, and browsers block it.
        const tab = env.open('', '_blank');

        return resolve()
            .then((link) => {
                if (!link) {
                    tab?.close();

                    return;
                }

                const href =
                    'https://wa.me/55' +
                    (options.phone ?? '') +
                    '?text=' +
                    encodeURIComponent(options.messagePrefix + link.url);

                if (tab) {
                    // Severed while still about:blank, so wa.me never holds a
                    // live window.opener on the clinical app.
                    tab.opener = null;
                    tab.location = href;
                } else {
                    env.assign(href);
                }

                server.delivered(link.ulid, 'whatsapp');
            })
            .catch(() => {
                tab?.close();
                notices.failed();
            });
    }

    return { copy, whatsapp };
}
