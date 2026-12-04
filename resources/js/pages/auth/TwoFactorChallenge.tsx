import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import AuthLayout, {
    AuthBackLink,
    AuthFieldError,
    AuthHeading,
    AuthSubmit,
    fieldClasses,
    labelClasses,
} from '@/layouts/auth';

export default function TwoFactorChallenge() {
    const { data, setData, post, processing, errors, clearErrors } = useForm({
        code: '',
        recovery_code: '',
    });
    const [usingRecoveryCode, setUsingRecoveryCode] = useState(false);

    function toggle() {
        setUsingRecoveryCode((current) => !current);
        setData({ code: '', recovery_code: '' });
        clearErrors();
    }

    return (
        <AuthLayout>
            {usingRecoveryCode ? (
                <AuthHeading
                    title="Código de"
                    accent="recuperação."
                    description="Confirme o acesso à sua conta informando um dos seus códigos de recuperação de emergência."
                />
            ) : (
                <AuthHeading
                    title="Código de"
                    accent="autenticação."
                    description="Informe o código de autenticação fornecido pelo seu aplicativo autenticador."
                />
            )}

            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    post('/two-factor-challenge', { preserveState: true });
                }}
            >
                {usingRecoveryCode ? (
                    <div className="flex flex-col gap-2">
                        <label htmlFor="recovery_code" className={labelClasses}>
                            Código de recuperação
                        </label>
                        <input
                            key="recovery_code"
                            id="recovery_code"
                            type="text"
                            value={data.recovery_code}
                            onChange={(event) => setData('recovery_code', event.target.value)}
                            required
                            autoFocus
                            autoComplete="one-time-code"
                            className={fieldClasses}
                        />
                        <AuthFieldError>{errors.recovery_code}</AuthFieldError>
                    </div>
                ) : (
                    <div className="flex flex-col gap-2">
                        <label htmlFor="code" className={labelClasses}>
                            Código de autenticação
                        </label>
                        <input
                            key="code"
                            id="code"
                            type="text"
                            inputMode="numeric"
                            pattern="[0-9]*"
                            maxLength={6}
                            value={data.code}
                            onChange={(event) => setData('code', event.target.value.replace(/\D/g, ''))}
                            placeholder="000000"
                            required
                            autoFocus
                            autoComplete="one-time-code"
                            className={`${fieldClasses} text-center tracking-[0.5em]`}
                        />
                        <AuthFieldError>{errors.code}</AuthFieldError>
                    </div>
                )}

                <AuthSubmit disabled={processing}>Continuar</AuthSubmit>
            </form>

            <p className="mt-6 text-center text-[0.78rem] text-warm-grey">
                <span className="opacity-70">ou você pode </span>
                <button
                    type="button"
                    onClick={toggle}
                    className="font-medium underline underline-offset-2 transition-colors hover:text-rose"
                >
                    {usingRecoveryCode ? 'entrar com um código de autenticação' : 'entrar com um código de recuperação'}
                </button>
            </p>

            <AuthBackLink href="/login">Voltar ao login</AuthBackLink>
        </AuthLayout>
    );
}
