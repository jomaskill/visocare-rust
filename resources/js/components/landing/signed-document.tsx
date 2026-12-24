const fields = [
    ['Procedimento', 'Toxina botulínica'],
    ['Paciente', 'Ana C. C.'],
    ['CPF', '529.***.***-25'],
    ['Identidade', 'Conferida em consultório'],
    ['Responsável', 'Marina Duarte, CRO MG-069427'],
    ['Assinado em', '08/09/2026 14:32 (America/Sao_Paulo)'],
];

export default function SignedDocument({ className = '' }: { className?: string }) {
    return (
        <figure className={className}>
            <div
                role="img"
                aria-label="Ilustração de um termo de consentimento assinado: procedimento, paciente com dados mascarados, profissional responsável com registro no conselho, assinatura e código de verificação público"
                className="border border-ink/20 bg-white"
            >
                <div aria-hidden="true">
                    <div className="p-6 sm:p-10">
                        <p className="text-2xl font-semibold tracking-tight text-ink sm:text-3xl">
                            Termo de consentimento
                        </p>

                        <dl className="mt-6 divide-y divide-ink/10 border-y border-ink/10 text-sm sm:text-base">
                            {fields.map(([term, value]) => (
                                <div
                                    key={term}
                                    className="grid grid-cols-[7rem_1fr] gap-4 py-2.5 sm:grid-cols-[9rem_1fr]"
                                >
                                    <dt className="text-ink-muted">{term}</dt>
                                    <dd className={term === 'CPF' ? 'font-mono text-ink' : 'text-ink'}>{value}</dd>
                                </div>
                            ))}
                        </dl>

                        <div className="mt-8 max-w-72">
                            <svg viewBox="0 0 280 84" className="w-full text-wine" fill="none" stroke="currentColor">
                                <path
                                    strokeWidth="2.4"
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M14 68C30 52 48 20 58 12c6-4 4 12 2 26-2 15-3 28 3 27 4-1 8-9 12-16M30 48c14-4 30-6 42-5M76 50c1 6-2 15 2 15 5 0 8-16 14-16 5 0 0 15 5 15 6 0 10-15 17-15 5 0 4 3 2 5-5-6-15 0-15 7 0 8 12 4 15-7 0 6 0 11 5 10 8-2 12-14 18-24M178 22c-6-10-26-2-31 18-5 19 7 29 20 24 9-3 14-10 20-12 4 2-2 11 4 11 8 0 14-10 24-10s16 5 27 2c8-2 14-5 24-9"
                                />
                            </svg>
                            <p className="border-t border-ink pt-2 text-sm text-ink-muted">Assinatura do paciente</p>
                        </div>
                    </div>

                    <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-3 bg-wine px-6 py-5 text-white sm:px-10">
                        <div>
                            <p className="text-sm text-white/80">Código de verificação</p>
                            <p className="mt-0.5 font-mono text-xl tracking-wide sm:text-2xl">7K3M-Q9RT-2XWP</p>
                        </div>
                        <p className="flex items-center gap-2 font-medium">
                            <svg
                                viewBox="0 0 20 20"
                                className="size-5"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2"
                            >
                                <path d="m4 10.5 4 4 8-9" />
                            </svg>
                            Documento íntegro
                        </p>
                    </div>
                </div>
            </div>
            <figcaption className="mt-3 text-sm text-ink-muted">Ilustração, sem dados de paciente.</figcaption>
        </figure>
    );
}
