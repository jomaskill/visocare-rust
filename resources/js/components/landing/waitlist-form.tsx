import { Link, useForm, usePage } from '@inertiajs/react';

export interface Profession {
    value: string;
    label: string;
}

const fieldClasses =
    'mt-1 block min-h-11 w-full rounded-xl border border-rose-soft bg-ivory/40 px-3.5 py-2.5 text-ink transition-colors focus:border-rose-deep focus:bg-white';

/** Progressive formatting only: the server normalizes and validates the same value. */
function formatWhatsapp(value: string): string {
    const digits = value.replace(/\D/g, '').slice(0, 11);

    if (digits.length === 0) {
        return '';
    }

    if (digits.length <= 2) {
        return `(${digits}`;
    }

    if (digits.length <= 7) {
        return `(${digits.slice(0, 2)}) ${digits.slice(2)}`;
    }

    if (digits.length <= 10) {
        return `(${digits.slice(0, 2)}) ${digits.slice(2, 6)}-${digits.slice(6)}`;
    }

    return `(${digits.slice(0, 2)}) ${digits.slice(2, 7)}-${digits.slice(7)}`;
}

export default function WaitlistForm({ professions, formToken }: { professions: Profession[]; formToken: string }) {
    const { flash, props } = usePage();
    const { waitlistJoined } = flash;
    const { data, setData, post, processing, errors } = useForm({
        name: '',
        whatsapp: '',
        email: '',
        profession: '',
        interested_in_nudges: false,
        consent: false,
        website: '',
        t: formToken,
    });

    if (waitlistJoined === true) {
        return (
            <>
                <h3 className="text-xl font-bold text-ink">Você está na lista.</h3>

                <ul className="mt-4 space-y-2 text-ink-muted">
                    <li>Vamos entrar em contato pelo WhatsApp que você informou.</li>
                    <li>Se não conseguirmos pelo WhatsApp, usamos o e-mail como alternativa.</li>
                    <li>Os convites saem em lotes pequenos, conforme abrem vagas no beta fechado.</li>
                    <li>Não há mais nada para você fazer agora.</li>
                </ul>

                <p className="mt-6 text-sm text-ink-muted">
                    Quer sair da lista a qualquer momento? Veja a{' '}
                    <Link href="/privacidade" className="text-rose-deep underline underline-offset-4">
                        Política de privacidade
                    </Link>
                    .
                </p>
            </>
        );
    }

    return (
        <>
            <p className="text-sm text-ink-muted">
                Usamos seu nome, WhatsApp, e-mail e profissão só para enviar o convite do beta e avisos sobre o
                VisoCare.
            </p>

            <form
                className="mt-6 space-y-4"
                onSubmit={(event) => {
                    event.preventDefault();
                    post('/lista-de-espera', {
                        onError: (failed) => {
                            if (failed.waitlist) {
                                setData((current) => ({ ...current, consent: false, interested_in_nudges: false }));
                            }
                        },
                    });
                }}
            >
                <div className="absolute -left-[9999px] h-px w-px overflow-hidden" aria-hidden="true">
                    <label htmlFor="website">Não preencha este campo</label>
                    <input
                        type="text"
                        id="website"
                        name="website"
                        value={data.website}
                        onChange={(event) => setData('website', event.target.value)}
                        autoComplete="off"
                        tabIndex={-1}
                    />
                </div>

                {props.errors.waitlist && (
                    <p role="alert" className="rounded-lg border border-rose-soft bg-white px-3 py-2 text-sm text-ink">
                        {props.errors.waitlist}
                    </p>
                )}

                <div>
                    <label htmlFor="name" className="block text-sm font-medium text-ink">
                        Nome
                    </label>
                    <input
                        type="text"
                        id="name"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        autoComplete="name"
                        aria-invalid={errors.name ? true : undefined}
                        aria-describedby={errors.name ? 'name-error' : undefined}
                        className={fieldClasses}
                    />
                    {errors.name && (
                        <p id="name-error" className="mt-1 text-sm text-rose-deep">
                            {errors.name}
                        </p>
                    )}
                </div>

                <div>
                    <label htmlFor="whatsapp" className="block text-sm font-medium text-ink">
                        WhatsApp
                    </label>
                    <input
                        type="tel"
                        id="whatsapp"
                        value={data.whatsapp}
                        onChange={(event) => setData('whatsapp', formatWhatsapp(event.target.value))}
                        inputMode="tel"
                        autoComplete="tel"
                        placeholder="(31) 99999-8888"
                        maxLength={15}
                        aria-invalid={errors.whatsapp ? true : undefined}
                        aria-describedby={errors.whatsapp ? 'whatsapp-hint whatsapp-error' : 'whatsapp-hint'}
                        className={fieldClasses}
                    />
                    <p id="whatsapp-hint" className="mt-1 text-xs text-ink-muted">
                        Formato: (DDD) 9XXXX-XXXX
                    </p>
                    {errors.whatsapp && (
                        <p id="whatsapp-error" className="mt-1 text-sm text-rose-deep">
                            {errors.whatsapp}
                        </p>
                    )}
                </div>

                <div>
                    <label htmlFor="email" className="block text-sm font-medium text-ink">
                        E-mail
                    </label>
                    <input
                        type="email"
                        id="email"
                        value={data.email}
                        onChange={(event) => setData('email', event.target.value.replace(/\s+/g, '').toLowerCase())}
                        inputMode="email"
                        autoComplete="email"
                        placeholder="voce@exemplo.com.br"
                        spellCheck={false}
                        aria-invalid={errors.email ? true : undefined}
                        aria-describedby={errors.email ? 'email-error' : undefined}
                        className={fieldClasses}
                    />
                    {errors.email && (
                        <p id="email-error" className="mt-1 text-sm text-rose-deep">
                            {errors.email}
                        </p>
                    )}
                </div>

                <div>
                    <label htmlFor="profession" className="block text-sm font-medium text-ink">
                        Profissão
                    </label>
                    <select
                        id="profession"
                        value={data.profession}
                        onChange={(event) => setData('profession', event.target.value)}
                        aria-invalid={errors.profession ? true : undefined}
                        aria-describedby={errors.profession ? 'profession-error' : undefined}
                        className={fieldClasses}
                    >
                        <option value="" disabled>
                            Selecione
                        </option>
                        {professions.map((profession) => (
                            <option key={profession.value} value={profession.value}>
                                {profession.label}
                            </option>
                        ))}
                    </select>
                    {errors.profession && (
                        <p id="profession-error" className="mt-1 text-sm text-rose-deep">
                            {errors.profession}
                        </p>
                    )}
                </div>

                <div className="flex items-start gap-2">
                    <input
                        type="checkbox"
                        id="interested_in_nudges"
                        checked={data.interested_in_nudges}
                        onChange={(event) => setData('interested_in_nudges', event.target.checked)}
                        className="mt-1"
                    />
                    <label htmlFor="interested_in_nudges" className="text-sm text-ink-muted">
                        Tenho interesse em lembretes de retorno
                    </label>
                </div>

                <div>
                    <div className="flex items-start gap-2">
                        <input
                            type="checkbox"
                            id="consent"
                            checked={data.consent}
                            onChange={(event) => setData('consent', event.target.checked)}
                            className="mt-1"
                            aria-invalid={errors.consent ? true : undefined}
                            aria-describedby={errors.consent ? 'consent-error' : undefined}
                        />
                        <label htmlFor="consent" className="text-sm text-ink-muted">
                            Concordo em receber o convite e as novidades do VisoCare por WhatsApp e e-mail, conforme a{' '}
                            <Link href="/privacidade" className="text-rose-deep underline underline-offset-4">
                                Política de privacidade
                            </Link>
                            .
                        </label>
                    </div>
                    {errors.consent && (
                        <p id="consent-error" className="mt-1 text-sm text-rose-deep">
                            {errors.consent}
                        </p>
                    )}
                </div>

                <button
                    type="submit"
                    disabled={processing}
                    className="inline-flex min-h-12 w-full items-center justify-center rounded-full bg-rose-deep px-6 font-semibold text-white disabled:opacity-70 sm:w-auto"
                >
                    Entrar na lista de espera
                </button>

                <p className="text-xs text-ink-muted">Beta fechado · acesso por convite</p>
            </form>
        </>
    );
}
