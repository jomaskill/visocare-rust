import { router, useForm, usePage } from '@inertiajs/react';

import AuthLayout, { AuthHeading, AuthStatus, AuthSubmit } from '@/layouts/auth';

export default function VerifyEmail() {
    const { status } = usePage<{ status: string | null }>().props;
    const { post, processing } = useForm({});

    return (
        <AuthLayout>
            <AuthHeading
                title="Verifique seu"
                accent="e-mail"
                description="Verifique seu endereço de e-mail clicando no link que acabamos de enviar um e-mail para você."
            />

            <AuthStatus status={status} />

            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    post('/email/verification-notification');
                }}
            >
                <AuthSubmit disabled={processing}>Reenviar o email de verificação</AuthSubmit>
            </form>

            <div className="mt-8 text-center">
                <button
                    type="button"
                    onClick={() => router.post('/logout')}
                    className="cursor-pointer text-[0.72rem] tracking-[0.08em] text-warm-grey transition-colors hover:text-rose"
                >
                    Sair
                </button>
            </div>
        </AuthLayout>
    );
}
