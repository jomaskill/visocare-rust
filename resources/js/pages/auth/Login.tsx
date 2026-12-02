import { Link, useForm, usePage } from '@inertiajs/react';

const grain =
    "url(\"data:image/svg+xml,%3Csvg viewBox='0 0 256 256' xmlns='http://www.w3.org/2000/svg'%3E%3Cfilter id='n'%3E%3CfeTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'/%3E%3C/filter%3E%3Crect width='100%25' height='100%25' filter='url(%23n)' opacity='1'/%3E%3C/svg%3E\")";

const notch = '[clip-path:polygon(0_0,calc(100%-10px)_0,100%_10px,100%_100%,10px_100%,0_calc(100%-10px))]';

const fieldClasses =
    'w-full appearance-none rounded-none border-0 border-b border-hairline bg-transparent py-3 font-body text-[0.95rem] font-light text-ink outline-none transition-colors placeholder:text-rose-soft focus:border-rose';

const labelClasses = 'text-[0.68rem] font-medium uppercase tracking-[0.15em] text-warm-grey';

export default function Login() {
    const { status } = usePage<{ status: string | null }>().props;
    const { data, setData, post, processing, errors } = useForm({
        email: '',
        password: '',
        remember: false,
    });

    return (
        <div className="min-h-svh overflow-x-hidden font-body font-light">
            <div
                aria-hidden="true"
                className="pointer-events-none fixed inset-0 z-100 opacity-[0.025]"
                style={{ backgroundImage: grain }}
            />

            <div className="grid min-h-svh grid-cols-1 min-[900px]:grid-cols-2">
                <div className="relative hidden flex-col justify-between overflow-hidden bg-panel-dark p-12 min-[900px]:flex">
                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -left-[20%] -top-[20%] h-[80%] w-[80%]"
                        style={{
                            background: 'radial-gradient(circle, rgba(193,128,128,0.18) 0%, transparent 65%)',
                        }}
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

                    <div className="relative z-10 flex items-center gap-3">
                        <img src="/logo.webp" alt="VisoCare" className="h-9 w-auto opacity-90 brightness-0 invert" />
                    </div>

                    <div className="relative z-10">
                        <h2 className="font-display text-[clamp(3rem,5vw,4.5rem)] font-light leading-[0.95] tracking-[-0.02em] text-white/90">
                            Cada paciente,
                            <br />
                            <em className="block italic text-rose">uma história.</em>
                        </h2>
                        <div className="my-7 h-px w-10 bg-rose-soft opacity-50" />
                        <p className="max-w-[30ch] text-[0.82rem] leading-[1.7] text-white/35">
                            Documentação clínica precisa para profissionais de estética avançada.
                        </p>
                    </div>

                    <div className="relative z-10 flex gap-6">
                        <Stat value="∞" label="Pacientes" />
                        <div className="w-px self-stretch bg-white/10" />
                        <Stat value="☁" label="Google Drive" />
                        <div className="w-px self-stretch bg-white/10" />
                        <Stat value="📱" label="Mobile-first" />
                    </div>

                    <div
                        aria-hidden="true"
                        className="pointer-events-none absolute -bottom-[5%] -right-[5%] select-none font-display text-[clamp(14rem,22vw,20rem)] font-light italic leading-none text-transparent [-webkit-text-stroke:1px_rgba(193,128,128,0.1)]"
                    >
                        V
                    </div>
                </div>

                <div className="flex min-h-svh flex-col items-center justify-center px-[clamp(1.5rem,6vw,5rem)] py-[clamp(2rem,6vw,4rem)]">
                    <Link href="/" className="mb-12 flex items-center gap-2.5 min-[900px]:hidden">
                        <img src="/logo.webp" alt="VisoCare" className="h-8 w-auto" />
                    </Link>

                    <div className="w-full max-w-100 animate-fade-up opacity-0">
                        <h1 className="mb-2 font-display text-[clamp(2rem,4vw,2.75rem)] font-light leading-[1.1] tracking-[-0.01em] text-ink">
                            Bem-vinda
                            <br />
                            de <em className="italic text-rose">volta.</em>
                        </h1>
                        <p className="mb-10 text-[0.82rem] text-warm-grey">Acesse sua conta para continuar</p>

                        {status && (
                            <div className="mb-6 rounded border border-rose/20 bg-rose/8 px-4 py-3 text-[0.8rem] text-rose-deep">
                                {status}
                            </div>
                        )}

                        <form
                            onSubmit={(event) => {
                                event.preventDefault();
                                post('/login');
                            }}
                        >
                            <div className="flex flex-col gap-7">
                                <div className="flex flex-col gap-2">
                                    <label htmlFor="email" className={labelClasses}>
                                        E-mail
                                    </label>
                                    <input
                                        id="email"
                                        type="email"
                                        value={data.email}
                                        onChange={(event) => setData('email', event.target.value)}
                                        placeholder="sua@clinica.com"
                                        required
                                        autoFocus
                                        autoComplete="email"
                                        className={fieldClasses}
                                    />
                                    {errors.email && <p className="text-[0.72rem] text-rose-deep">{errors.email}</p>}
                                </div>

                                <div className="flex flex-col gap-2">
                                    <label htmlFor="password" className={labelClasses}>
                                        Senha
                                    </label>
                                    <input
                                        id="password"
                                        type="password"
                                        value={data.password}
                                        onChange={(event) => setData('password', event.target.value)}
                                        placeholder="••••••••"
                                        required
                                        autoComplete="current-password"
                                        className={fieldClasses}
                                    />
                                    {errors.password && (
                                        <p className="text-[0.72rem] text-rose-deep">{errors.password}</p>
                                    )}
                                </div>

                                <label className="-mt-2 flex cursor-pointer items-center gap-2">
                                    <input
                                        type="checkbox"
                                        checked={data.remember}
                                        onChange={(event) => setData('remember', event.target.checked)}
                                        className="size-3.5 shrink-0 cursor-pointer rounded-sm border border-hairline bg-transparent accent-rose"
                                    />
                                    <span className="text-[0.72rem] tracking-[0.05em] text-warm-grey">Lembrar-me</span>
                                </label>
                            </div>

                            <button
                                type="submit"
                                disabled={processing}
                                className={`group mt-10 flex w-full items-center justify-center gap-2.5 bg-rose px-6 py-4 font-body text-[0.78rem] font-medium uppercase tracking-[0.15em] text-white transition hover:-translate-y-px hover:bg-rose-deep active:translate-y-0 disabled:opacity-70 ${notch}`}
                            >
                                Entrar
                                <svg
                                    width="14"
                                    height="14"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="2"
                                    className="transition-transform group-hover:translate-x-[3px]"
                                >
                                    <path d="M5 12h14M12 5l7 7-7 7" />
                                </svg>
                            </button>
                        </form>

                        <div className="mt-8 text-center">
                            <Link
                                href="/"
                                className="inline-flex items-center gap-1.5 text-[0.72rem] tracking-[0.08em] text-warm-grey transition-colors hover:text-rose"
                            >
                                <svg
                                    width="12"
                                    height="12"
                                    viewBox="0 0 24 24"
                                    fill="none"
                                    stroke="currentColor"
                                    strokeWidth="2"
                                >
                                    <path d="M19 12H5M12 19l-7-7 7-7" />
                                </svg>
                                Voltar ao início
                            </Link>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    );
}

function Stat({ value, label }: { value: string; label: string }) {
    return (
        <div className="flex flex-col gap-0.5">
            <div className="font-display text-[1.75rem] font-light leading-none text-white/80">{value}</div>
            <div className="text-[0.65rem] uppercase tracking-[0.15em] text-white/25">{label}</div>
        </div>
    );
}
