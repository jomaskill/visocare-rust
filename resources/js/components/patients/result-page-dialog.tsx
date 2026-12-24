import { router } from '@inertiajs/react';
import { Copy } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';

import { WhatsAppIcon } from '@/components/icons';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';

export interface ResultPage {
    link: {
        url: string;
        /** An inline SVG drawn by the server. */
        qrCode: string;
        whatsappUrl: string | null;
        /** `dd/mm/aaaa hh:mm`, or `null` while the patient hasn't opened it. */
        lastOpened: string | null;
    } | null;
    /** Why the page can't be created, or `null` when it can. */
    blocker: string | null;
}

const primaryClasses =
    'flex min-h-11 w-full items-center justify-center gap-2 rounded-xl bg-[#C18080] px-4 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60';
const secondaryClasses =
    'flex min-h-11 flex-1 items-center justify-center gap-2 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95';

/** Creates the patient's private page and hands over its link: scanned in the chair, copied or sent. */
export function ResultPageDialog({
    open,
    onOpenChange,
    patientId,
    resultPage: { link, blocker },
    onEditPatient,
}: {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    patientId: number;
    resultPage: ResultPage;
    onEditPatient: () => void;
}) {
    const [processing, setProcessing] = useState(false);
    const endpoint = `/patients/${patientId}/result-page`;
    const options = {
        preserveScroll: true,
        onStart: () => setProcessing(true),
        onFinish: () => setProcessing(false),
        onError: (errors: Record<string, string>) => {
            toast.error(errors.result_page ?? 'Não foi possível concluir. Tente novamente.');
        },
    };

    async function copy(url: string) {
        try {
            await navigator.clipboard.writeText(url);
            toast.success('Link copiado!');
        } catch {
            toast.error('Não foi possível copiar o link.');
        }
    }

    function replace() {
        if (window.confirm('Gerar um novo link? O link atual deixa de funcionar.')) {
            router.put(endpoint, {}, options);
        }
    }

    function revoke() {
        if (window.confirm('Desativar a página? O paciente perde o acesso pelo link atual.')) {
            router.delete(endpoint, options);
        }
    }

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="max-h-[calc(100dvh-1rem)] w-[calc(100%-1rem)] max-w-sm overflow-y-auto rounded-2xl p-5 sm:w-full sm:p-6">
                <div className="space-y-4">
                    <div className="space-y-1 pe-8">
                        <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                            Meu Resultado
                        </DialogTitle>
                        <DialogDescription className="text-sm text-zinc-500">
                            Página particular do paciente, com fotos de antes e depois e datas de retorno. Só abre com o
                            CPF e a data de nascimento.
                        </DialogDescription>
                    </div>

                    {blocker && (
                        <div className="space-y-2 rounded-xl border border-amber-100 bg-amber-50 p-3">
                            <p className="text-sm text-amber-800">{blocker}</p>
                            <button
                                type="button"
                                onClick={onEditPatient}
                                className="min-h-11 text-sm font-medium text-amber-900 underline underline-offset-4"
                            >
                                Editar dados do paciente
                            </button>
                        </div>
                    )}

                    {link === null && !blocker && (
                        <button
                            type="button"
                            disabled={processing}
                            onClick={() => router.post(endpoint, {}, options)}
                            className={primaryClasses}
                        >
                            Criar página
                        </button>
                    )}

                    {link !== null && (
                        <>
                            <p className="text-sm text-zinc-500">
                                {link.lastOpened
                                    ? `Aberta pelo paciente em ${link.lastOpened}.`
                                    : 'O paciente ainda não abriu a página.'}
                            </p>
                            {!blocker && (
                                <>
                                    <div
                                        role="img"
                                        aria-label="QR code do link da página"
                                        className="mx-auto w-fit rounded-xl border border-zinc-100 bg-white p-4 [&_svg]:size-48"
                                        dangerouslySetInnerHTML={{ __html: link.qrCode }}
                                    />
                                    <p className="text-center text-xs text-zinc-500">
                                        Peça ao paciente para apontar a câmera do celular.
                                    </p>

                                    <div className="flex gap-2">
                                        <button
                                            type="button"
                                            onClick={() => void copy(link.url)}
                                            className={secondaryClasses}
                                        >
                                            <Copy aria-hidden="true" className="size-4" />
                                            Copiar link
                                        </button>
                                        {link.whatsappUrl && (
                                            <a
                                                href={link.whatsappUrl}
                                                target="_blank"
                                                rel="noopener"
                                                className={secondaryClasses}
                                            >
                                                <WhatsAppIcon className="size-4 text-emerald-600" />
                                                WhatsApp
                                            </a>
                                        )}
                                    </div>
                                </>
                            )}

                            <div className="flex justify-between border-t border-zinc-100 pt-2 text-xs font-medium">
                                {!blocker && (
                                    <button
                                        type="button"
                                        disabled={processing}
                                        onClick={replace}
                                        className="min-h-11 text-zinc-500 hover:text-zinc-700"
                                    >
                                        Gerar novo link
                                    </button>
                                )}
                                <button
                                    type="button"
                                    disabled={processing}
                                    onClick={revoke}
                                    className="ms-auto min-h-11 text-red-500 hover:text-red-600"
                                >
                                    Desativar página
                                </button>
                            </div>
                        </>
                    )}
                </div>
            </DialogContent>
        </Dialog>
    );
}
