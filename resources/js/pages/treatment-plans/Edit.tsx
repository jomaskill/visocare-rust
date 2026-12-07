import { Link, router } from '@inertiajs/react';
import { ArrowLeft, Check, ChevronDown, ChevronUp, Clipboard, Download, Link as LinkIcon, Send } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';

import { Field, FieldError, Input, Label } from '@/components/form';
import { BackgroundPhoto } from '@/components/treatment-plans/background-photo';
import { type CatalogItem, FaceMarkingPad } from '@/components/treatment-plans/face-marking-pad';
import AppLayout from '@/layouts/app';
import type { Marker } from '@/lib/face-marking';

interface Props {
    patient: { id: number; name: string };
    plan: {
        id: number;
        title: string;
        markers: Marker[];
        backgroundUrl: string | null;
        sent: boolean;
        publicUrl: string | null;
    };
    catalog: CatalogItem[];
    phaseColors: { phase: number; color: string }[];
    textColors: string[];
    inks: string[];
}

type Errors = Partial<Record<'title' | 'background_photo' | 'markers', string>>;

const floatingPanel =
    'absolute bottom-0 origin-bottom-right transform-gpu rounded-2xl border border-[#D5B9B2] bg-white/95 p-1.5 shadow-[0_18px_55px_rgba(76,45,45,0.24),0_5px_18px_rgba(193,128,128,0.18),inset_0_1px_0_rgba(255,255,255,0.85)] backdrop-blur lg:rounded-3xl lg:p-2';

const secondaryAction =
    'flex min-h-10 flex-1 items-center justify-center gap-1.5 rounded-xl border border-[#C18080] px-2.5 py-2 text-xs font-medium text-[#C18080] transition-all hover:bg-[#FAF5F5] active:scale-95 lg:min-h-12 lg:gap-2 lg:rounded-2xl lg:px-4 lg:py-3 lg:text-sm';

const toggleButton =
    'flex min-h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-zinc-200 text-zinc-400 transition-colors hover:bg-zinc-50 hover:text-zinc-600 lg:min-h-12 lg:w-12 lg:rounded-2xl';

/**
 * The Livewire `treatment-plans.edit` page.
 */
export default function Edit({ patient, plan, catalog, phaseColors, textColors, inks }: Props) {
    const [title, setTitle] = useState(plan.title);
    const [photo, setPhoto] = useState<File | null>(null);
    const [photoUrl, setPhotoUrl] = useState<string | null>(null);
    const [removed, setRemoved] = useState(false);
    const [markers, setMarkers] = useState<Marker[]>(plan.markers);
    const [errors, setErrors] = useState<Errors>({});
    const [processing, setProcessing] = useState(false);
    const [downloading, setDownloading] = useState(false);
    const [actionsOpen, setActionsOpen] = useState(true);

    useEffect(() => () => void (photoUrl && URL.revokeObjectURL(photoUrl)), [photoUrl]);

    const backgroundUrl = photoUrl ?? (removed ? null : plan.backgroundUrl);

    function choosePhoto(file: File) {
        setPhoto(file);
        setPhotoUrl(URL.createObjectURL(file));
    }

    function clearPhoto() {
        setPhoto(null);
        setPhotoUrl(null);
        setRemoved(true);
    }

    function save() {
        const form = new FormData();

        form.append('title', title);
        form.append('markers', JSON.stringify(markers));
        form.append('remove_background', removed ? '1' : '0');

        if (photo) {
            form.append('background_photo', photo);
        }

        router.put(`/treatment-plans/${plan.id}`, form, {
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
            onError: (failed) => setErrors(failed as Errors),
        });
    }

    async function downloadPdf() {
        setDownloading(true);

        try {
            await downloadDraftPdf(plan.id, markers);
        } catch {
            toast.error('Não foi possível gerar o PDF.');
        } finally {
            setDownloading(false);
        }
    }

    function generateLink() {
        if (!window.confirm('Gerar link público e marcar como enviado?')) {
            return;
        }

        router.post(`/treatment-plans/${plan.id}/link`, {}, { preserveState: true, preserveScroll: true });
    }

    return (
        <AppLayout current="orcamentos">
            <div className="mx-auto max-w-2xl space-y-6 pb-36">
                <div className="flex items-center gap-3">
                    <Link
                        href={`/patients/${patient.id}`}
                        aria-label="Voltar"
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </Link>
                    <div>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Editar Orçamento Visual</h1>
                        <p className="text-xs text-zinc-400">{patient.name}</p>
                    </div>
                </div>

                {plan.sent ? (
                    <div className="space-y-2 rounded-2xl border border-emerald-200 bg-emerald-50 px-4 py-3">
                        <div className="flex items-center gap-2">
                            <Send aria-hidden="true" className="size-4 shrink-0 text-emerald-500" />
                            <p className="text-sm font-medium text-emerald-700">Orçamento enviado ao paciente</p>
                        </div>
                        {plan.publicUrl && <ShareLink url={plan.publicUrl} tone="emerald" />}
                    </div>
                ) : (
                    plan.publicUrl && (
                        <div className="space-y-2 rounded-2xl border border-zinc-200 bg-zinc-50 px-4 py-3">
                            <p className="text-xs font-medium text-zinc-500">Link de compartilhamento</p>
                            <ShareLink url={plan.publicUrl} tone="zinc" />
                        </div>
                    )
                )}

                <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <Field>
                        <Label htmlFor="title">Título do orçamento</Label>
                        <Input
                            id="title"
                            value={title}
                            onChange={(event) => setTitle(event.target.value)}
                            placeholder="Ex.: Plano de Tratamento Facial"
                            invalid={!!errors.title}
                        />
                        <FieldError>{errors.title}</FieldError>
                    </Field>
                </div>

                <BackgroundPhoto
                    url={backgroundUrl}
                    error={errors.background_photo}
                    onChoose={choosePhoto}
                    onClear={clearPhoto}
                />

                <div className="rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">
                    <FaceMarkingPad
                        markers={markers}
                        onChange={setMarkers}
                        defaultBackgroundUrl="/face-draw.webp"
                        photoUrl={backgroundUrl}
                        catalog={catalog}
                        phaseColors={Object.fromEntries(phaseColors.map(({ phase, color }) => [phase, color]))}
                        textColors={textColors}
                        inks={inks}
                    />
                    <FieldError>{errors.markers}</FieldError>
                </div>

                <div
                    className="fixed inset-x-3 bottom-20 z-[60] mx-auto h-[3.25rem] max-w-2xl lg:inset-x-6 lg:bottom-5 lg:h-[4rem]"
                    data-testid="treatment-plan-actions"
                >
                    {actionsOpen ? (
                        <div className={`${floatingPanel} inset-x-0`}>
                            <div className="grid grid-cols-[1fr_1fr_1fr_auto] gap-1.5 lg:flex lg:gap-2">
                                <button
                                    type="button"
                                    onClick={save}
                                    disabled={processing}
                                    className="flex min-h-10 flex-1 items-center justify-center gap-1.5 rounded-xl bg-[#C18080] px-2.5 py-2 text-xs font-medium text-white shadow-sm transition-all active:scale-95 disabled:opacity-60 lg:min-h-12 lg:gap-2 lg:rounded-2xl lg:px-4 lg:py-3 lg:text-sm"
                                >
                                    <Check aria-hidden="true" className="size-3.5 lg:size-4" />
                                    Salvar
                                </button>

                                <button
                                    type="button"
                                    onClick={downloadPdf}
                                    disabled={downloading}
                                    className="flex min-h-10 flex-1 items-center justify-center gap-1.5 rounded-xl border border-zinc-200 px-2.5 py-2 text-xs font-medium text-zinc-600 transition-all hover:bg-zinc-50 active:scale-95 disabled:opacity-60 lg:min-h-12 lg:gap-2 lg:rounded-2xl lg:px-4 lg:py-3 lg:text-sm"
                                >
                                    <Download aria-hidden="true" className="size-3.5 lg:size-4" />
                                    PDF
                                </button>

                                {plan.publicUrl ? (
                                    <button
                                        type="button"
                                        onClick={() => copyLink(plan.publicUrl!)}
                                        className={secondaryAction}
                                    >
                                        <Clipboard aria-hidden="true" className="size-3.5 lg:size-4" />
                                        Copiar link
                                    </button>
                                ) : (
                                    <button type="button" onClick={generateLink} className={secondaryAction}>
                                        <LinkIcon aria-hidden="true" className="size-3.5 lg:size-4" />
                                        Gerar link
                                    </button>
                                )}

                                <button
                                    type="button"
                                    onClick={() => setActionsOpen(false)}
                                    aria-expanded="true"
                                    aria-label="Recolher ações do orçamento"
                                    className={toggleButton}
                                >
                                    <ChevronDown aria-hidden="true" className="size-3.5 lg:size-4" />
                                </button>
                            </div>
                        </div>
                    ) : (
                        <div className={`${floatingPanel} right-0`}>
                            <button
                                type="button"
                                onClick={() => setActionsOpen(true)}
                                aria-expanded="false"
                                aria-label="Expandir ações do orçamento"
                                className={toggleButton}
                            >
                                <ChevronUp aria-hidden="true" className="size-3.5 lg:size-4" />
                            </button>
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}

/** Prints the markers on the pad, saved or not, as `Edit::downloadPdf` does. */
async function downloadDraftPdf(planId: number, markers: Marker[]) {
    const xsrf = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/)?.[1];
    const response = await fetch(`/treatment-plans/${planId}/pdf`, {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            Accept: 'application/pdf',
            ...(xsrf ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) } : {}),
        },
        body: new URLSearchParams({ markers: JSON.stringify(markers) }),
    });

    if (!response.ok || !response.headers.get('content-type')?.includes('application/pdf')) {
        throw new Error(`The PDF failed with ${response.status}.`);
    }

    const name = /filename="([^"]+)"/.exec(response.headers.get('content-disposition') ?? '')?.[1] ?? 'orcamento.pdf';
    const url = URL.createObjectURL(await response.blob());
    const link = document.createElement('a');

    link.href = url;
    link.download = name;
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function copyLink(url: string) {
    void navigator.clipboard.writeText(url).then(() => toast.success('Link copiado!'));
}

function ShareLink({ url, tone }: { url: string; tone: 'emerald' | 'zinc' }) {
    const border = tone === 'emerald' ? 'border-emerald-200' : 'border-zinc-200';
    const button = tone === 'emerald' ? 'text-emerald-600 hover:bg-emerald-100' : 'text-zinc-500 hover:bg-zinc-100';

    return (
        <div className="flex items-center gap-2">
            <input
                type="text"
                readOnly
                value={url}
                aria-label="Link de compartilhamento"
                className={`flex-1 truncate rounded-lg border bg-white px-3 py-1.5 text-xs text-zinc-500 select-all ${border}`}
            />
            <button
                type="button"
                onClick={() => copyLink(url)}
                aria-label="Copiar link"
                className={`flex size-7 shrink-0 items-center justify-center rounded-lg border bg-white transition-colors ${border} ${button}`}
            >
                <Clipboard aria-hidden="true" className="size-3.5" />
            </button>
        </div>
    );
}
