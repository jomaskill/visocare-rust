import { Link, useForm } from '@inertiajs/react';
import { ArrowLeft, Copy, ExternalLink } from 'lucide-react';
import { toast } from 'sonner';

import { Description, Field, FieldError, Label, Textarea } from '@/components/form';
import AppLayout from '@/layouts/app';

interface Props {
    page: { intro: string; evaluation: string; services: number[]; showPrices: boolean };
    services: { id: number; name: string; price: string }[];
    mayShowPrices: boolean;
    /** The council and registration are on file, as the page has to show them. */
    canPublish: boolean;
    /** `null` while the page is not published. */
    url: string | null;
}

/** Sets up the page a professional sends to whoever asks "quanto custa?". */
export default function PricePage({ page, services, mayShowPrices, canPublish, url }: Props) {
    const { data, setData, transform, put, processing, errors } = useForm({
        intro: page.intro,
        evaluation: page.evaluation,
        services: page.services,
        show_prices: page.showPrices,
        published: url !== null,
    });

    function toggle(id: number) {
        setData(
            'services',
            data.services.includes(id) ? data.services.filter((chosen) => chosen !== id) : [...data.services, id],
        );
    }

    function save(published: boolean) {
        transform((fields) => ({ ...fields, published }));
        put('/settings/price-page', { preserveScroll: true });
    }

    async function copy(link: string) {
        try {
            await navigator.clipboard.writeText(link);
            toast.success('Link copiado!');
        } catch {
            toast.error('Não foi possível copiar o link.');
        }
    }

    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-2xl space-y-6 pb-10">
                <div className="flex items-center gap-3">
                    <Link
                        href="/settings"
                        aria-label="Voltar para as configurações"
                        className="flex size-8 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-100 hover:text-zinc-600"
                    >
                        <ArrowLeft aria-hidden="true" className="size-4" />
                    </Link>
                    <div>
                        <h1 className="font-serif text-xl font-semibold text-charcoal">Página “Quanto custa”</h1>
                        <p className="text-sm text-zinc-500">
                            Envie o link a quem pergunta o preço. A pessoa pede uma avaliação e aparece no seu painel.
                        </p>
                    </div>
                </div>

                {url && (
                    <div className="space-y-3 rounded-2xl border border-emerald-100 bg-emerald-50 p-4">
                        <p className="text-sm font-medium text-emerald-900">Página publicada</p>
                        <p className="text-sm break-all text-emerald-900">{url}</p>
                        <div className="flex flex-wrap gap-2">
                            <button
                                type="button"
                                onClick={() => void copy(url)}
                                className="inline-flex min-h-11 items-center gap-2 rounded-xl bg-white px-4 text-sm font-medium text-zinc-700"
                            >
                                <Copy aria-hidden="true" className="size-4" />
                                Copiar link
                            </button>
                            <a
                                href={url}
                                target="_blank"
                                rel="noopener"
                                className="inline-flex min-h-11 items-center gap-2 rounded-xl bg-white px-4 text-sm font-medium text-zinc-700"
                            >
                                <ExternalLink aria-hidden="true" className="size-4" />
                                Abrir
                            </a>
                        </div>
                    </div>
                )}

                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        save(true);
                    }}
                    noValidate
                    className="space-y-6 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
                >
                    {!mayShowPrices && (
                        <p className="rounded-xl bg-amber-50 px-4 py-3 text-sm text-amber-900">
                            {canPublish
                                ? 'O código de ética da odontologia restringe a divulgação de preços. A página não mostra valores, e os textos não podem citar preço, gratuidade, desconto ou forma de pagamento.'
                                : 'Preencha seu conselho e registro nas configurações para publicar a página.'}
                        </p>
                    )}

                    <Field>
                        <Label htmlFor="intro">Do que o valor depende</Label>
                        <Textarea
                            id="intro"
                            rows={4}
                            maxLength={1000}
                            value={data.intro}
                            onChange={(event) => setData('intro', event.target.value)}
                            invalid={!!errors.intro}
                        />
                        <FieldError>{errors.intro}</FieldError>
                    </Field>

                    <Field>
                        <Label htmlFor="evaluation">Como funciona a avaliação</Label>
                        <Textarea
                            id="evaluation"
                            rows={4}
                            maxLength={1000}
                            value={data.evaluation}
                            onChange={(event) => setData('evaluation', event.target.value)}
                            invalid={!!errors.evaluation}
                        />
                        <FieldError>{errors.evaluation}</FieldError>
                    </Field>

                    <fieldset className="space-y-1">
                        <legend className="text-sm font-medium text-zinc-800">Serviços na página</legend>
                        {services.length === 0 && (
                            <p className="text-sm text-zinc-500">
                                Seu catálogo está vazio.{' '}
                                <Link href="/settings/catalog" className="underline">
                                    Adicionar serviços
                                </Link>
                            </p>
                        )}
                        {services.map((service) => (
                            <label key={service.id} className="flex min-h-11 items-center gap-3 text-sm text-zinc-700">
                                <input
                                    type="checkbox"
                                    checked={data.services.includes(service.id)}
                                    onChange={() => toggle(service.id)}
                                    className="size-5 shrink-0 accent-[#C18080]"
                                />
                                {service.name}
                                {mayShowPrices && data.show_prices && (
                                    <span className="ms-auto text-zinc-500">{service.price}</span>
                                )}
                            </label>
                        ))}
                        <FieldError>{errors.services}</FieldError>
                    </fieldset>

                    {mayShowPrices && (
                        <Field>
                            <label className="flex min-h-11 items-center gap-3 text-sm font-medium text-zinc-800">
                                <input
                                    type="checkbox"
                                    checked={data.show_prices}
                                    onChange={(event) => setData('show_prices', event.target.checked)}
                                    className="size-5 shrink-0 accent-[#C18080]"
                                />
                                Mostrar os preços do catálogo
                            </label>
                            <Description>
                                Confira antes as regras de publicidade do seu conselho. Serviços com preço zero aparecem
                                sem valor.
                            </Description>
                        </Field>
                    )}

                    <FieldError>{errors.published}</FieldError>

                    <div className="flex flex-wrap gap-2">
                        <button
                            type="submit"
                            disabled={processing || !canPublish}
                            className="min-h-11 rounded-xl bg-[#C18080] px-5 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60"
                        >
                            {url ? 'Salvar alterações' : 'Publicar página'}
                        </button>
                        <button
                            type="button"
                            disabled={processing}
                            onClick={() => save(false)}
                            className="min-h-11 rounded-xl bg-zinc-100 px-4 text-sm font-medium text-zinc-600 transition-all active:scale-95 disabled:opacity-60"
                        >
                            {url ? 'Tirar do ar' : 'Salvar sem publicar'}
                        </button>
                    </div>
                </form>
            </div>
        </AppLayout>
    );
}
