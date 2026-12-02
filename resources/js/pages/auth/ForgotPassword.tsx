import { useForm, usePage } from '@inertiajs/react';

import AuthLayout, {
    AuthBackLink,
    AuthFieldError,
    AuthHeading,
    AuthStatus,
    AuthSubmit,
    fieldClasses,
    labelClasses,
} from '@/layouts/auth';

export default function ForgotPassword() {
    const { status } = usePage<{ status: string | null }>().props;
    const { data, setData, post, processing, errors } = useForm({ email: '' });

    return (
        <AuthLayout>
            <AuthHeading
                title="Esqueceu a"
                accent="senha?"
                description="Digite seu e-mail para receber um link de redefinição de senha"
            />

            <AuthStatus status={status} />

            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    post('/forgot-password');
                }}
            >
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

                <AuthSubmit disabled={processing}>Enviar link</AuthSubmit>
            </form>

            <AuthBackLink href="/login">Voltar para entrar</AuthBackLink>
        </AuthLayout>
    );
}
