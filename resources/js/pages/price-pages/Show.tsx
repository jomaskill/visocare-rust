import { useForm } from '@inertiajs/react';
import { Check } from 'lucide-react';
import { useState } from 'react';

import { Field, FieldError, Input, Label } from '@/components/form';
import { StatusCard } from '@/components/public-signing/status-card';
import { noPreference, VisitPreferenceFields } from '@/components/visit-preference-fields';
import PublicPageLayout from '@/layouts/public-page';
import { formatPhone } from '@/lib/masks';

interface Props {
    slug: string;
    professional: { name: string; registration: string | null };
    intro: string | null;
    evaluation: string | null;
    services: { id: number; name: string; price: string | null }[];
    /** When the form was rendered, encrypted, to tell people from bots. */
    formToken: string;
}

/** "Quanto custa": what the price depends on, ending in a request for an evaluation. */
export default function Show({ slug, professional, intro, evaluation, services, formToken }: Props) {
    const [sent, setSent] = useState(false);
    const { data, setData, post, processing, errors } = useForm({
        name: '',
        phone: '',
        services: [] as number[],
        ...noPreference,
        consent: false,
        website: '',
        t: formToken,
    });

    function toggle(id: number) {
        setData(
            'services',
            data.services.includes(id) ? data.services.filter((chosen) => chosen !== id) : [...data.services, id],
        );
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        post(`/quanto-custa/${slug}/avaliacao`, { onSuccess: () => setSent(true) });
    }

    if (sent) {
        return (
            <PublicPageLayout>
                <div className="mx-auto max-w-lg">
                    <StatusCard icon={Check} tone="green" title="Pedido enviado">
                        <p className="text-sm leading-relaxed text-zinc-600">
                            {professional.name} vai falar com você pelo WhatsApp para combinar o horário.
                        </p>
                    </StatusCard>
                </div>
            </PublicPageLayout>
        );
    }

    return (
        <PublicPageLayout>
            <div className="mx-auto max-w-lg space-y-8">
                <header className="space-y-1">
                    <h1 className="font-serif text-2xl font-semibold text-[#2C2C2C]">Quanto custa?</h1>
                    <p className="text-sm text-zinc-600">
                        {professional.name}
                        {professional.registration && ` · ${professional.registration}`}
                    </p>
                </header>

                {intro && <p className="text-base leading-relaxed whitespace-pre-line text-zinc-700">{intro}</p>}

                {evaluation && (
                    <section aria-labelledby="avaliacao" className="space-y-2">
                        <h2 id="avaliacao" className="font-serif text-lg font-semibold text-[#2C2C2C]">
                            Como funciona a avaliação
                        </h2>
                        <p className="text-base leading-relaxed whitespace-pre-line text-zinc-700">{evaluation}</p>
                    </section>
                )}

                <form
                    onSubmit={submit}
                    noValidate
                    className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm"
                >
                    <h2 className="font-serif text-lg font-semibold text-[#2C2C2C]">Pedir uma avaliação</h2>

                    <div className="absolute -left-[9999px] h-px w-px overflow-hidden" aria-hidden="true">
                        <label htmlFor="website">Não preencha este campo</label>
                        <input
                            type="text"
                            id="website"
                            value={data.website}
                            onChange={(event) => setData('website', event.target.value)}
                            autoComplete="off"
                            tabIndex={-1}
                        />
                    </div>

                    {services.length > 0 && (
                        <fieldset className="space-y-1">
                            <legend className="text-sm font-medium text-zinc-800">O que interessa a você?</legend>
                            {services.map((service) => (
                                <label
                                    key={service.id}
                                    className="flex min-h-11 items-center gap-3 text-sm text-zinc-700"
                                >
                                    <input
                                        type="checkbox"
                                        checked={data.services.includes(service.id)}
                                        onChange={() => toggle(service.id)}
                                        className="size-5 shrink-0 accent-[#C18080]"
                                    />
                                    {service.name}
                                    {service.price && (
                                        <span className="ms-auto text-end text-zinc-500">{service.price}</span>
                                    )}
                                </label>
                            ))}
                            {services.some((service) => service.price) && (
                                <p className="text-xs text-zinc-500">
                                    Valores de referência. O orçamento final sai na avaliação.
                                </p>
                            )}
                        </fieldset>
                    )}

                    <Field>
                        <Label htmlFor="name">Seu nome</Label>
                        <Input
                            id="name"
                            value={data.name}
                            onChange={(event) => setData('name', event.target.value)}
                            autoComplete="name"
                            invalid={!!errors.name}
                        />
                        <FieldError>{errors.name}</FieldError>
                    </Field>

                    <Field>
                        <Label htmlFor="phone">Seu WhatsApp</Label>
                        <Input
                            id="phone"
                            type="tel"
                            value={data.phone}
                            onChange={(event) => setData('phone', formatPhone(event.target.value))}
                            placeholder="(31) 99999-8888"
                            autoComplete="tel-national"
                            invalid={!!errors.phone}
                        />
                        <FieldError>{errors.phone}</FieldError>
                    </Field>

                    <VisitPreferenceFields
                        id="evaluation"
                        value={data}
                        errors={errors}
                        onChange={(change) => setData((current) => ({ ...current, ...change }))}
                    />

                    <div>
                        <label className="flex items-start gap-3 text-sm text-zinc-600">
                            <input
                                type="checkbox"
                                checked={data.consent}
                                onChange={(event) => setData('consent', event.target.checked)}
                                className="mt-0.5 size-5 shrink-0 accent-[#C18080]"
                            />
                            Concordo que {professional.name} use estes dados para falar comigo sobre a avaliação.
                        </label>
                        <FieldError>{errors.consent}</FieldError>
                    </div>

                    <button
                        type="submit"
                        disabled={processing}
                        className="min-h-12 w-full rounded-xl bg-[#C18080] text-sm font-semibold text-white transition-all active:scale-95 disabled:opacity-60"
                    >
                        Pedir avaliação
                    </button>
                    <p className="text-xs text-zinc-500">
                        O horário será combinado com você.{' '}
                        <a href="/privacidade" className="underline">
                            Política de privacidade
                        </a>
                    </p>
                </form>
            </div>
        </PublicPageLayout>
    );
}
