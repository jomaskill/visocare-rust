import { useForm } from '@inertiajs/react';

import AuthLayout, {
    AuthBackLink,
    AuthFieldError,
    AuthHeading,
    AuthSubmit,
    fieldClasses,
    labelClasses,
} from '@/layouts/auth';

interface Props {
    token: string;
    email: string;
}

export default function ResetPassword({ token, email }: Props) {
    const { data, setData, post, processing, errors, reset } = useForm({
        token,
        email,
        password: '',
        password_confirmation: '',
    });

    return (
        <AuthLayout>
            <AuthHeading title="Redefinir" accent="senha." description="Por favor, insira sua nova senha abaixo" />

            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    post('/reset-password', { onFinish: () => reset('password', 'password_confirmation') });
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
                            readOnly
                            autoComplete="username"
                            className={`${fieldClasses} text-warm-grey`}
                        />
                        <AuthFieldError>{errors.email}</AuthFieldError>
                    </div>

                    <div className="flex flex-col gap-2">
                        <label htmlFor="password" className={labelClasses}>
                            Nova senha
                        </label>
                        <input
                            id="password"
                            type="password"
                            value={data.password}
                            onChange={(event) => setData('password', event.target.value)}
                            required
                            autoFocus
                            autoComplete="new-password"
                            className={fieldClasses}
                        />
                        <AuthFieldError>{errors.password}</AuthFieldError>
                    </div>

                    <div className="flex flex-col gap-2">
                        <label htmlFor="password_confirmation" className={labelClasses}>
                            Confirmar senha
                        </label>
                        <input
                            id="password_confirmation"
                            type="password"
                            value={data.password_confirmation}
                            onChange={(event) => setData('password_confirmation', event.target.value)}
                            required
                            autoComplete="new-password"
                            className={fieldClasses}
                        />
                    </div>
                </div>

                <AuthSubmit disabled={processing}>Redefinir senha</AuthSubmit>
            </form>

            <AuthBackLink href="/forgot-password">Pedir um novo link</AuthBackLink>
        </AuthLayout>
    );
}
