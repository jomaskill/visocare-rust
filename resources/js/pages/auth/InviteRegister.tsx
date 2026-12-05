import { Link, useForm } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AuthBackLink, AuthFieldError, AuthSubmit, fieldClasses, labelClasses } from '@/layouts/auth';
import { formatCpf } from '@/lib/masks';

interface Council {
    value: string;
    acronym: string;
    label: string;
    registrationExample: string;
}

interface Props {
    action: string;
    councils: Council[];
    electronicTermsText: string;
}

const grain =
    "url(\"data:image/svg+xml,%3Csvg viewBox='0 0 256 256' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='1'/%3E%3C/svg%3E\")";

const features = [
    'Prontuário e pacientes',
    'Procedimentos e fotos',
    'Assinatura eletrônica',
    'Central de documentos',
    'Orçamentos com link público',
    'Agenda e retornos',
];

const steps = ['Crie sua conta', 'Cadastre seu primeiro paciente', 'Siga o tour do app'];

export default function InviteRegister({ action, councils, electronicTermsText }: Props) {
    const { data, setData, post, processing, errors, hasErrors, reset } = useForm({
        name: '',
        title: '',
        council: '',
        council_registration: '',
        cpf: '',
        email: '',
        password: '',
        password_confirmation: '',
        accepted_electronic_terms: false,
    });

    const selected = councils.find((council) => council.value === data.council);

    const invalid = (field: keyof typeof errors) =>
        errors[field] ? { 'aria-invalid': true, 'aria-describedby': `${field}-error` } : {};

    return (
        <InviteLayout>
            <h1 className="mb-1.5 font-display text-[clamp(2rem,4vw,2.75rem)] font-light leading-[1.1] tracking-[-0.01em] text-ink">
                Criar sua
                <br />
                <em className="italic text-rose">conta.</em>
            </h1>
            <p className="mb-8 text-[0.82rem] text-warm-grey">Preencha seus dados profissionais para começar</p>

            <form
                className="flex flex-col gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    const form = event.currentTarget;
                    post(action, {
                        onFinish: () => reset('password', 'password_confirmation'),
                        onError: () => focusFirstInvalid(form),
                    });
                }}
            >
                <Field id="name" label="Nome completo" error={errors.name}>
                    <input
                        id="name"
                        type="text"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        placeholder="João Silva"
                        required
                        autoFocus
                        autoComplete="name"
                        className={inviteFieldClasses}
                        {...invalid('name')}
                    />
                </Field>

                <div className="grid grid-cols-2 gap-6">
                    <Field id="title" label="Título" error={errors.title}>
                        <input
                            id="title"
                            type="text"
                            value={data.title}
                            onChange={(event) => setData('title', event.target.value)}
                            placeholder="Dr. / Drª."
                            required
                            autoComplete="honorific-prefix"
                            className={inviteFieldClasses}
                            {...invalid('title')}
                        />
                    </Field>

                    <Field id="council" label="Conselho profissional" error={errors.council}>
                        <select
                            id="council"
                            value={data.council}
                            onChange={(event) => setData('council', event.target.value)}
                            required
                            className={inviteFieldClasses}
                            {...invalid('council')}
                        >
                            <option value="" disabled>
                                Selecione
                            </option>
                            {councils.map((council) => (
                                <option key={council.value} value={council.value}>
                                    {council.acronym} — {council.label}
                                </option>
                            ))}
                        </select>
                    </Field>
                </div>

                <Field id="council_registration" label="Registro profissional" error={errors.council_registration}>
                    <input
                        id="council_registration"
                        type="text"
                        value={data.council_registration}
                        onChange={(event) => setData('council_registration', event.target.value)}
                        placeholder={selected ? `Ex.: ${selected.registrationExample}` : 'Selecione o conselho'}
                        maxLength={50}
                        required
                        className={inviteFieldClasses}
                        {...invalid('council_registration')}
                    />
                </Field>

                <Field id="cpf" label="CPF" error={errors.cpf}>
                    <input
                        id="cpf"
                        type="text"
                        value={data.cpf}
                        onChange={(event) => setData('cpf', formatCpf(event.target.value))}
                        placeholder="000.000.000-00"
                        inputMode="numeric"
                        required
                        className={inviteFieldClasses}
                        {...invalid('cpf')}
                    />
                </Field>

                <Field id="email" label="E-mail" error={errors.email}>
                    <input
                        id="email"
                        type="email"
                        value={data.email}
                        onChange={(event) => setData('email', event.target.value)}
                        placeholder="sua@clinica.com"
                        required
                        autoComplete="email"
                        className={inviteFieldClasses}
                        {...invalid('email')}
                    />
                </Field>

                <Field id="password" label="Senha" error={errors.password}>
                    <input
                        id="password"
                        type="password"
                        value={data.password}
                        onChange={(event) => setData('password', event.target.value)}
                        placeholder="Mínimo 10 caracteres"
                        required
                        autoComplete="new-password"
                        className={inviteFieldClasses}
                        {...invalid('password')}
                    />
                </Field>

                <Field id="password_confirmation" label="Confirmar senha">
                    <input
                        id="password_confirmation"
                        type="password"
                        value={data.password_confirmation}
                        onChange={(event) => setData('password_confirmation', event.target.value)}
                        placeholder="Repita a senha"
                        required
                        autoComplete="new-password"
                        className={inviteFieldClasses}
                    />
                </Field>

                <div>
                    <div className="my-2 flex items-center gap-3">
                        <span className="h-px flex-1 bg-hairline" />
                        <span className="text-[0.6rem] uppercase tracking-[0.15em] text-rose-soft">
                            Assinatura eletrônica
                        </span>
                        <span className="h-px flex-1 bg-hairline" />
                    </div>

                    <label className="flex cursor-pointer items-start gap-2.5 rounded-md border border-rose-soft bg-[#FDFBF9] p-3">
                        <input
                            id="accepted_electronic_terms"
                            type="checkbox"
                            checked={data.accepted_electronic_terms}
                            onChange={(event) => setData('accepted_electronic_terms', event.target.checked)}
                            className="mt-[0.2rem] shrink-0 aria-invalid:outline-2 aria-invalid:outline-offset-2 aria-invalid:outline-rose-deep"
                            {...invalid('accepted_electronic_terms')}
                        />
                        <span className="text-[0.75rem] leading-[1.6] text-warm-grey">{electronicTermsText}</span>
                    </label>

                    {errors.accepted_electronic_terms && (
                        <p id="accepted_electronic_terms-error" className="mt-2 text-[0.7rem] text-rose-deep">
                            {errors.accepted_electronic_terms}
                        </p>
                    )}
                </div>

                {hasErrors && (
                    <p
                        role="alert"
                        className="border-l-2 border-rose-deep bg-rose/8 px-3.5 py-2.5 text-[0.78rem] leading-normal text-ink"
                    >
                        Não foi possível criar sua conta. Revise os campos destacados acima.
                    </p>
                )}

                <AuthSubmit disabled={processing}>{processing ? 'Criando conta...' : 'Criar conta'}</AuthSubmit>
            </form>

            <AuthBackLink href="/login">Já tenho uma conta</AuthBackLink>
        </InviteLayout>
    );
}

const inviteFieldClasses = `${fieldClasses} aria-invalid:border-rose-deep`;

function focusFirstInvalid(form: HTMLFormElement) {
    requestAnimationFrame(() => {
        const field = form.querySelector<HTMLElement>('[aria-invalid=true]');

        if (!field) {
            return;
        }

        const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        field.scrollIntoView({ block: 'center', behavior: reduced ? 'auto' : 'smooth' });
        field.focus({ preventScroll: true });
    });
}

function Field({ id, label, error, children }: { id: string; label: string; error?: string; children: ReactNode }) {
    return (
        <div className="flex flex-col gap-2">
            <label htmlFor={id} className={labelClasses}>
                {label}
            </label>
            {children}
            {error && (
                <div id={`${id}-error`}>
                    <AuthFieldError>{error}</AuthFieldError>
                </div>
            )}
        </div>
    );
}

function InviteLayout({ children }: { children: ReactNode }) {
    return (
        <div className="min-h-svh overflow-x-hidden font-body font-light">
            <div
                aria-hidden="true"
                className="pointer-events-none fixed inset-0 z-100 opacity-[0.025]"
                style={{ backgroundImage: grain }}
            />

            <div className="grid min-h-svh grid-cols-1 min-[900px]:grid-cols-2">
                <div className="sticky top-0 hidden h-svh flex-col justify-between overflow-hidden bg-panel-dark p-12 min-[900px]:flex">
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -left-[20%] -top-[20%] h-[80%] w-[80%]"
                        style={{ background: 'radial-gradient(circle, rgba(193,128,128,0.18) 0%, transparent 65%)' }}
                    />
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute inset-0"
                        style={{
                            backgroundImage:
                                'linear-gradient(rgba(219,202,197,0.04) 1px, transparent 1px), linear-gradient(90deg, rgba(219,202,197,0.04) 1px, transparent 1px)',
                            backgroundSize: '60px 60px',
                        }}
                    />

                    <div className="relative z-10">
                        <img
                            src="/logo.webp"
                            alt="VisoCare"
                            className="h-[34px] w-auto opacity-90 brightness-0 invert"
                        />
                    </div>

                    <div className="relative z-10 min-h-0 flex-1 overflow-y-auto py-8 [scrollbar-width:none]">
                        <p className="mb-3 text-[0.6rem] uppercase tracking-[0.28em] text-rose-soft">
                            Seu convite chegou
                        </p>
                        <h2 className="font-display text-[clamp(2.6rem,4.5vw,3.9rem)] font-light leading-[0.98] tracking-[-0.02em] text-white/90">
                            Você está no
                            <br />
                            <em className="block italic text-rose">beta fechado.</em>
                        </h2>
                        <div className="my-7 h-px w-10 bg-rose-soft opacity-50" />
                        <p className="max-w-[30ch] text-[0.82rem] leading-[1.7] text-white/35">
                            Abrimos poucas vagas por vez, e a sua acabou de ser liberada.
                        </p>

                        <BrandLabel>O que você já pode usar</BrandLabel>
                        <ul className="grid grid-cols-2 gap-x-5 gap-y-2">
                            {features.map((feature) => (
                                <li
                                    key={feature}
                                    className="flex items-baseline gap-2 text-[0.75rem] leading-[1.4] text-white/70"
                                >
                                    <span className="size-[5px] shrink-0 -translate-y-px rounded-full bg-rose" />
                                    {feature}
                                </li>
                            ))}
                        </ul>

                        <BrandLabel>Durante o beta</BrandLabel>
                        <p className="text-[0.78rem] leading-[1.65] text-white/55">
                            O uso é <strong className="font-medium text-rose">gratuito</strong>, sem cartão e sem
                            cobrança — o preço final será definido junto com quem está usando.
                        </p>

                        <BrandLabel>Como começar</BrandLabel>
                        <ol className="flex flex-col gap-2">
                            {steps.map((step, index) => (
                                <li key={step} className="flex items-center gap-2.5 text-[0.75rem] text-white/70">
                                    <span className="min-w-[1.35rem] font-display text-[0.95rem] italic text-rose">
                                        {String(index + 1).padStart(2, '0')}
                                    </span>
                                    {step}
                                </li>
                            ))}
                        </ol>
                    </div>

                    <div className="relative z-10 inline-flex items-center gap-2 self-start rounded-full border border-rose/20 bg-rose/10 px-3.5 py-1.5 text-[0.7rem] uppercase tracking-[0.12em] text-rose-soft">
                        <span className="size-[5px] animate-pulse rounded-full bg-rose" />
                        Acesso exclusivo por convite
                    </div>

                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -bottom-[5%] -right-[5%] select-none font-display text-[clamp(14rem,22vw,20rem)] font-light italic leading-none text-transparent [-webkit-text-stroke:1px_rgba(193,128,128,0.1)]"
                    >
                        V
                    </div>
                </div>

                <div className="flex min-h-svh flex-col items-center px-[clamp(1.5rem,6vw,5rem)] py-[clamp(2rem,6vw,4rem)] min-[900px]:justify-center">
                    <Link href="/" className="mb-10 flex items-center self-start min-[900px]:hidden">
                        <img src="/logo.webp" alt="VisoCare" className="h-[30px] w-auto" />
                    </Link>

                    <div className="w-full max-w-[420px] animate-fade-up opacity-0">
                        <div className="mb-7 border-b border-hairline pb-6 min-[900px]:hidden">
                            <span className="mb-2 block text-[0.6rem] uppercase tracking-[0.25em] text-rose">
                                Seu convite chegou
                            </span>
                            <p className="mb-2 font-display text-[1.85rem] font-light leading-[1.08] tracking-[-0.01em] text-ink">
                                Você está no <em className="italic text-rose">beta fechado.</em>
                            </p>
                            <p className="text-[0.8rem] leading-[1.65] text-warm-grey">
                                Abrimos poucas vagas por vez, e a sua acabou de ser liberada. Durante o beta, o uso é
                                gratuito e sem cartão.
                            </p>
                        </div>

                        {children}
                    </div>
                </div>
            </div>
        </div>
    );
}

function BrandLabel({ children }: { children: ReactNode }) {
    return <p className="mb-3.5 mt-7 text-[0.58rem] font-medium uppercase tracking-[0.22em] text-rose">{children}</p>;
}
