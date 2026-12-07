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
    const {
        status,
        googleSignInEnabled,
        errors: pageErrors,
    } = usePage<{
        status: string | null;
        googleSignInEnabled: boolean;
        errors: Record<string, string>;
    }>().props;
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

            {googleSignInEnabled && (
                <>
                    <div className="mt-7 flex items-center gap-3 text-[0.68rem] uppercase tracking-[0.15em] text-warm-grey before:h-px before:flex-1 before:bg-hairline after:h-px after:flex-1 after:bg-hairline">
                        ou
                    </div>

                    {/* A plain anchor: this leaves the app for Google. */}
                    <a
                        href="/auth/google/redirect"
                        className="mt-7 flex w-full items-center justify-center gap-[0.6rem] border border-hairline bg-transparent p-[1.1rem] font-body text-[0.78rem] font-medium uppercase tracking-[0.08em] text-ink no-underline transition-colors hover:border-rose hover:bg-[rgba(193,128,128,0.04)] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-rose [clip-path:polygon(0_0,calc(100%-10px)_0,100%_10px,100%_100%,10px_100%,0_calc(100%-10px))]"
                    >
                        <svg width="18" height="18" viewBox="0 0 48 48" aria-hidden="true">
                            <path
                                fill="#FFC107"
                                d="M43.611 20.083H42V20H24v8h11.303c-1.649 4.657-6.08 8-11.303 8-6.627 0-12-5.373-12-12s5.373-12 12-12c3.059 0 5.842 1.154 7.961 3.039l5.657-5.657C34.046 6.053 29.268 4 24 4 12.955 4 4 12.955 4 24s8.955 20 20 20 20-8.955 20-20c0-1.341-.138-2.65-.389-3.917z"
                            />
                            <path
                                fill="#FF3D00"
                                d="M6.306 14.691l6.571 4.819C14.655 15.108 18.961 12 24 12c3.059 0 5.842 1.154 7.961 3.039l5.657-5.657C34.046 6.053 29.268 4 24 4 16.318 4 9.656 8.337 6.306 14.691z"
                            />
                            <path
                                fill="#4CAF50"
                                d="M24 44c5.166 0 9.86-1.977 13.409-5.192l-6.19-5.238C29.211 35.091 26.715 36 24 36c-5.202 0-9.619-3.317-11.283-7.946l-6.522 5.025C9.505 39.556 16.227 44 24 44z"
                            />
                            <path
                                fill="#1976D2"
                                d="M43.611 20.083H42V20H24v8h11.303a12.04 12.04 0 0 1-4.087 5.571l.003-.002 6.19 5.238C36.971 39.205 44 34 44 24c0-1.341-.138-2.65-.389-3.917z"
                            />
                        </svg>
                        Continuar com o Google
                    </a>
                </>
            )}

            {/* Shown even when Google is off: credentials can change between the refusal and this render. */}
            {pageErrors.google && (
                <p role="alert" className="mt-3 text-center text-[0.72rem] text-rose-deep">
                    {pageErrors.google}
                </p>
            )}

            <AuthBackLink href="/">Voltar ao início</AuthBackLink>
        </AuthLayout>
    );
}
