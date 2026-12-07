import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

const tones = {
    green: 'border-green-100 bg-green-50 text-green-500',
    amber: 'border-amber-100 bg-amber-50 text-amber-500',
    zinc: 'border-zinc-200 bg-zinc-100 text-zinc-400',
};

/** A step with nothing left to fill in: what happened and what to do next. */
export function StatusCard({
    icon: Icon,
    tone,
    title,
    children,
}: {
    icon: LucideIcon;
    tone: keyof typeof tones;
    title: string;
    children: ReactNode;
}) {
    return (
        <div className="space-y-3 rounded-2xl border border-zinc-100 bg-white p-6 text-center shadow-sm sm:p-8">
            <div className={cn('mx-auto flex size-14 items-center justify-center rounded-full border', tones[tone])}>
                <Icon aria-hidden="true" className="size-8" />
            </div>
            <h2 className="font-serif text-lg font-semibold text-[#2C2C2C]">{title}</h2>
            {children}
        </div>
    );
}

/** The header every form step opens with. */
export function StepHeader({ icon: Icon, title, subtitle }: { icon: LucideIcon; title: string; subtitle?: string }) {
    return (
        <div className="flex items-center gap-3">
            <div className="flex size-10 items-center justify-center rounded-full border border-[#DBCAC5] bg-[#FAF5F5]">
                <Icon aria-hidden="true" className="size-5 text-[#C18080]" />
            </div>
            <div>
                <h1 className="font-serif text-base font-semibold text-[#2C2C2C]">{title}</h1>
                {subtitle && <p className="text-xs text-zinc-400">{subtitle}</p>}
            </div>
        </div>
    );
}

/**
 * What the clinic records to prove the signature, said before anything is
 * collected (LGPD arts. 8º § 1º and 9º).
 */
export function PrivacyNotice({ professional }: { professional: { name: string; registration: string | null } }) {
    return (
        <div className="space-y-1.5 rounded-xl border border-zinc-200 bg-zinc-50 p-3">
            <p className="text-[11px] font-semibold tracking-wider text-zinc-400 uppercase">
                Como esta assinatura é comprovada
            </p>

            <p className="text-[11px] leading-relaxed text-zinc-500">
                Para comprovar a autoria e a integridade da assinatura, registramos: nome, CPF, data de nascimento,
                endereço IP, identificação do dispositivo (user agent), data e hora, e a imagem da assinatura. Esses
                dados são usados apenas para essa finalidade e para a guarda do documento pelo prazo legal.
            </p>

            <p className="text-[11px] leading-relaxed text-zinc-500">
                Base legal: art. 7º, II e V, e art. 11, II, "f", da Lei nº 13.709/2018 (LGPD). Responsável pelo
                tratamento: {professional.name}
                {professional.registration ? ` — ${professional.registration}` : ''}. Você pode solicitar informações
                sobre seus dados a qualquer momento (art. 18 da LGPD).
            </p>
        </div>
    );
}

/** The step's primary button. */
export function ContinueButton({
    processing,
    onClick,
    children = 'Continuar',
}: {
    processing: boolean;
    onClick: () => void;
    children?: ReactNode;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            disabled={processing}
            className="w-full rounded-xl bg-[#C18080] py-2.5 text-sm font-medium text-white transition-all hover:bg-[#a06060] active:scale-95 disabled:opacity-60"
        >
            {children}
        </button>
    );
}
