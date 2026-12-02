import { Link, useForm, usePage } from '@inertiajs/react';

import AuthLayout, {
    AuthBackLink,
    AuthFieldError,
    AuthHeading,
    AuthStatus,
    AuthSubmit,
    fieldClasses,
    labelClasses,
} from '@/layouts/auth';

export default function Login() {
    const { status } = usePage<{ status: string | null }>().props;
    const { data, setData, post, processing, errors } = useForm({
        email: '',
        password: '',
        remember: false,
    });

    return (
        <AuthLayout>
            <AuthHeading
                title={
                    <>
                        Bem-vinda
                        <br />
                        de
                    </>
                }
                accent="volta."
                description="Acesse sua conta para continuar"
            />

            <AuthStatus status={status} />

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
                        <AuthFieldError>{errors.email}</AuthFieldError>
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
                        <AuthFieldError>{errors.password}</AuthFieldError>
                    </div>

                    <div className="-mt-2 flex items-center justify-between gap-4">
                        <label className="flex cursor-pointer items-center gap-2">
                            <input
                                type="checkbox"
                                checked={data.remember}
                                onChange={(event) => setData('remember', event.target.checked)}
                                className="size-3.5 shrink-0 cursor-pointer rounded-sm border border-hairline bg-transparent accent-rose"
                            />
                            <span className="text-[0.72rem] tracking-[0.05em] text-warm-grey">Lembrar-me</span>
                        </label>

                        <Link
                            href="/forgot-password"
                            className="text-[0.72rem] tracking-[0.05em] text-warm-grey transition-colors hover:text-rose"
                        >
                            Esqueceu a senha?
                        </Link>
                    </div>
                </div>

                <AuthSubmit disabled={processing}>Entrar</AuthSubmit>
            </form>

            <AuthBackLink href="/">Voltar ao início</AuthBackLink>
        </AuthLayout>
    );
}
