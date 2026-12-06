import { describe, expect, test, vi } from 'vite-plus/test';

import { type BrowserEnvironment, type SigningLink, signingLinkShare, whatsappDigits } from './signing-link-share';

const LINK: SigningLink = {
    ulid: '01J0000000000000000000000A',
    url: 'https://viso.test/assinar/anamnese/7?expires=1&signature=x',
};

function setup({
    answer = LINK as SigningLink | null,
    issuance = null as string | null,
    env = {} as Partial<BrowserEnvironment>,
} = {}) {
    const server = {
        forIssuance: vi.fn(() => Promise.resolve(answer)),
        forDocument: vi.fn(() => Promise.resolve(answer)),
        delivered: vi.fn(),
    };
    const notices = { copied: vi.fn(), unavailable: vi.fn(), failed: vi.fn() };
    const tab = { opener: {} as unknown, location: '' as unknown, close: vi.fn() };
    const writeText = vi.fn(() => Promise.resolve());
    const open = vi.fn(() => tab);
    const assign = vi.fn();
    const environment: BrowserEnvironment = {
        clipboard: { writeText } as unknown as Clipboard,
        ClipboardItem: undefined,
        open,
        assign,
        document: undefined,
        ...env,
    };
    const share = signingLinkShare(
        {
            issuance,
            phone: '31987654321',
            messagePrefix: 'Olá! Segue o link para assinar o documento Anamnese: ',
            server,
            notices,
        },
        environment,
    );

    return { share, server, notices, tab, writeText, open, assign };
}

describe('signingLinkShare', () => {
    test('a first copy with no link asks the document route and records the copy', async () => {
        const { share, server, notices, writeText } = setup();

        await share.copy();

        expect(server.forDocument).toHaveBeenCalledOnce();
        expect(writeText).toHaveBeenCalledWith(LINK.url);
        expect(server.delivered).toHaveBeenCalledWith(LINK.ulid, 'copy');
        expect(notices.copied).toHaveBeenCalledOnce();
    });

    test('a known issuance is asked about instead of the document', async () => {
        const { share, server } = setup({ issuance: 'abc' });

        await share.copy();

        expect(server.forIssuance).toHaveBeenCalledWith('abc');
        expect(server.forDocument).not.toHaveBeenCalled();
    });

    test('a null answer is announced once and sends nothing', async () => {
        const { share, server, notices, writeText } = setup({ answer: null });

        await share.copy();

        expect(notices.unavailable).toHaveBeenCalledOnce();
        expect(notices.failed).not.toHaveBeenCalled();
        expect(writeText).not.toHaveBeenCalled();
        expect(server.delivered).not.toHaveBeenCalled();
    });

    test('two taps while the first answer is pending make one server call', async () => {
        const { share, server } = setup();

        await Promise.all([share.copy(), share.copy()]);

        expect(server.forDocument).toHaveBeenCalledOnce();
    });

    test('a clipboard refusal reports a failed send', async () => {
        const { share, notices } = setup({
            env: { clipboard: { writeText: vi.fn(() => Promise.reject(new Error('no'))) } as unknown as Clipboard },
        });

        await share.copy();

        expect(notices.failed).toHaveBeenCalledOnce();
        expect(notices.copied).not.toHaveBeenCalled();
    });

    test('whatsapp claims the tab inside the tap and addresses it once the link is known', async () => {
        const { share, server, tab, open } = setup();

        const sending = share.whatsapp();
        expect(open).toHaveBeenCalledWith('', '_blank');
        await sending;

        expect(tab.opener).toBeNull();
        expect(tab.location).toBe(
            'https://wa.me/5531987654321?text=' +
                encodeURIComponent('Olá! Segue o link para assinar o documento Anamnese: ' + LINK.url),
        );
        expect(server.delivered).toHaveBeenCalledWith(LINK.ulid, 'whatsapp');
    });

    test('whatsapp closes the tab when there is nothing to send', async () => {
        const { share, tab, notices } = setup({ answer: null });

        await share.whatsapp();

        expect(tab.close).toHaveBeenCalledOnce();
        expect(notices.unavailable).toHaveBeenCalledOnce();
    });

    test('a blocked popup sends this page to WhatsApp instead', async () => {
        const { share, assign } = setup({ env: { open: vi.fn(() => null) } });

        await share.whatsapp();

        expect(assign).toHaveBeenCalledOnce();
    });
});

describe('whatsappDigits', () => {
    test('only reachable Brazilian numbers, without the country code twice', () => {
        expect(whatsappDigits('(31) 98765-4321')).toBe('31987654321');
        expect(whatsappDigits('+55 (31) 98765-4321')).toBe('31987654321');
        expect(whatsappDigits('5531987654')).toBe('5531987654');
        expect(whatsappDigits('98765-4321')).toBeNull();
        expect(whatsappDigits(null)).toBeNull();
    });
});
