export function Assinatura() {
    return (
        <div className="flex flex-col gap-3 p-3 text-[0.8rem]">
            <div className="flex items-center justify-between">
                <p className="font-bold text-ink">VisoCare</p>
                <p className="text-ink-muted">Verificação de assinatura</p>
            </div>

            <div className="inline-flex items-center gap-1.5 self-start rounded-full bg-emerald-50 px-2.5 py-1 text-emerald-700 ring-1 ring-emerald-200">
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                    <path d="M12 2 4 6v6c0 5 3.4 8.4 8 10 4.6-1.6 8-5 8-10V6l-8-4Z" />
                    <path d="m9 12 2 2 4-4" />
                </svg>
                <span className="font-semibold">Documento íntegro</span>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="mb-2 text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Documento</p>
                <dl className="space-y-1">
                    <Row term="Tipo" value="Termo de consentimento" />
                    <Row term="Procedimento" value="Toxina botulínica" />
                    <Row term="Assinado em" value="08/09/2026 14:32 (America/Sao_Paulo)" />
                    <Row term="Profissional responsável" value="Marina Duarte — CRO MG-069427" />
                </dl>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="mb-2 text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Signatário</p>
                <dl className="space-y-1">
                    <Row term="Nome" value="Ana C. C." />
                    <Row term="CPF" value="529.***.***-25" mono />
                    <Row term="Identidade" value="Conferida em consultório" />
                </dl>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="mb-2 text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                    Código de verificação
                </p>
                <p className="font-mono tabular-nums tracking-wider text-ink">7K3M-Q9RT-2XWP</p>
                <p className="mt-1 font-mono text-[0.7rem] text-ink-muted">/verificar/7K3M-Q9RT-2XWP</p>
            </div>
        </div>
    );
}

function Row({ term, value, mono = false }: { term: string; value: string; mono?: boolean }) {
    return (
        <div className="flex justify-between gap-2">
            <dt className="text-ink-muted">{term}</dt>
            <dd className={`text-right text-ink ${mono ? 'font-mono' : 'font-medium'}`}>{value}</dd>
        </div>
    );
}

export function Prontuario() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Prontuário</p>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <div className="flex items-center justify-between gap-2">
                    <p className="font-semibold text-ink">Ana C. C.</p>
                    <p className="font-mono text-ink-muted">529.***.***-25</p>
                </div>

                <div className="mt-2 flex flex-wrap items-center gap-1.5">
                    <span className="rounded-full bg-ivory-deep px-2 py-0.5 text-[0.65rem] font-medium text-ink-muted">
                        Anamnese
                    </span>
                    <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-[0.65rem] font-medium text-emerald-700">
                        Assinada
                    </span>
                    <span className="rounded-full bg-ivory-deep px-2 py-0.5 text-[0.65rem] font-medium text-ink-muted">
                        Autorização de Uso de Imagem
                    </span>
                    <span className="rounded-full bg-emerald-100 px-2 py-0.5 text-[0.65rem] font-medium text-emerald-700">
                        Assinada
                    </span>
                </div>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Procedimentos</p>
                <ul className="mt-2 space-y-1.5">
                    {[
                        ['12/08/2026', 'Toxina Botulínica', '4 fotos'],
                        ['05/06/2026', 'Preenchimento Labial', '3 fotos'],
                        ['20/03/2026', 'Skinbooster', '2 fotos'],
                    ].map(([date, procedure, photos]) => (
                        <li key={date} className="flex items-center justify-between gap-2">
                            <span className="text-ink-muted">{date}</span>
                            <span className="font-medium text-ink">{procedure}</span>
                            <span className="text-ink-muted">{photos}</span>
                        </li>
                    ))}
                </ul>
            </div>

            <span className="block rounded-full bg-rose-deep px-4 py-2 text-center text-[0.75rem] font-semibold text-white">
                Gerar Prontuário
            </span>
        </div>
    );
}

export function ProcedimentosFotos() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <div>
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                    Documentação fotográfica
                </p>
                <p className="mt-0.5 text-ink-muted">Toxina Botulínica · 12/08/2026</p>
            </div>

            {/* Every frame is the same neutral line-art face (public/face-draw.webp,
                a drawing, never a patient photo). Only the overlay changes. */}
            <div className="grid grid-cols-2 gap-2">
                <div className="relative aspect-square overflow-hidden rounded-xl bg-face-sketch ring-1 ring-ink/10">
                    <span className="absolute left-2 top-2 rounded-full bg-slate-100 px-2 py-0.5 text-[0.65rem] font-medium text-slate-700 ring-1 ring-slate-200">
                        Antes
                    </span>
                </div>

                <div className="relative aspect-square overflow-hidden rounded-xl bg-face-sketch ring-1 ring-ink/10">
                    <svg className="absolute inset-0 size-full" viewBox="0 0 100 100" aria-hidden="true">
                        <g stroke="#8F5757" strokeWidth="0.6" strokeDasharray="1.6 1.4" fill="none" opacity="0.7">
                            <path d="M31 22 Q50 15 69 22" />
                            <path d="M40 34 L60 34" />
                        </g>
                        <g fill="#8F5757" stroke="#FFFFFF" strokeWidth="0.8">
                            <circle cx="38" cy="21" r="2.1" />
                            <circle cx="50" cy="17.5" r="2.1" />
                            <circle cx="62" cy="21" r="2.1" />
                            <circle cx="44" cy="27" r="2.1" />
                            <circle cx="56" cy="27" r="2.1" />
                            <circle cx="46.5" cy="35" r="2.1" />
                            <circle cx="53.5" cy="35" r="2.1" />
                            <circle cx="50" cy="31" r="2.1" />
                            <circle cx="23" cy="42" r="2.1" />
                            <circle cx="21.5" cy="47.5" r="2.1" />
                            <circle cx="77" cy="42" r="2.1" />
                            <circle cx="78.5" cy="47.5" r="2.1" />
                        </g>
                        <g
                            fill="#8F5757"
                            fontFamily="ui-sans-serif, system-ui, sans-serif"
                            fontSize="4"
                            fontWeight="700"
                        >
                            <text x="72" y="16">
                                4U
                            </text>
                            <text x="59" y="37">
                                3U
                            </text>
                            <text x="82" y="54">
                                2U
                            </text>
                        </g>
                    </svg>
                    <span className="absolute left-2 top-2 rounded-full bg-violet-100 px-2 py-0.5 text-[0.65rem] font-medium text-violet-700 ring-1 ring-violet-200">
                        Marcação
                    </span>
                </div>

                <div className="relative aspect-square overflow-hidden rounded-xl bg-face-sketch ring-1 ring-ink/10">
                    <span className="absolute left-2 top-2 rounded-full bg-emerald-100 px-2 py-0.5 text-[0.65rem] font-medium text-emerald-700 ring-1 ring-emerald-200">
                        Depois
                    </span>
                </div>

                <div className="relative aspect-square overflow-hidden rounded-xl bg-face-sketch ring-1 ring-ink/10">
                    <span className="absolute left-2 top-2 rounded-full bg-sky-100 px-2 py-0.5 text-[0.65rem] font-medium text-sky-700 ring-1 ring-sky-200">
                        Retorno 15 dias
                    </span>
                    <span className="absolute bottom-2 right-2 rounded-full bg-white/90 px-2 py-0.5 text-[0.75rem] font-medium text-ink-muted ring-1 ring-ink/10">
                        27/08/2026
                    </span>
                </div>
            </div>

            <div className="flex items-center justify-center gap-2 text-ink-muted">
                <span aria-hidden="true" className="h-4 w-px bg-ink/20" />
                <span>Arraste para comparar</span>
            </div>
        </div>
    );
}

export function Orcamentos() {
    const plans = [
        {
            title: 'Protocolo facial',
            status: 'Enviado',
            tone: 'bg-blue-100 text-blue-700',
            patient: 'Ana C. C.',
            total: 'R$ 3.200,00',
        },
        {
            title: 'Lábios e contorno',
            status: 'Aprovado',
            tone: 'bg-emerald-100 text-emerald-700',
            patient: 'M. R. S.',
            total: 'R$ 1.850,00',
        },
        {
            title: 'Bioestimulação',
            status: 'Rascunho',
            tone: 'bg-zinc-100 text-zinc-700',
            patient: 'P. L.',
            total: 'R$ 2.400,00',
        },
    ];

    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Orçamentos Visuais</p>

            <ul className="space-y-2">
                {plans.map((plan) => (
                    <li key={plan.title} className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                        <div className="flex items-center justify-between gap-2">
                            <p className="font-medium text-ink">{plan.title}</p>
                            <span className={`rounded-full px-2 py-0.5 text-[0.65rem] font-medium ${plan.tone}`}>
                                {plan.status}
                            </span>
                        </div>
                        <div className="mt-1 flex items-center justify-between gap-2 text-ink-muted">
                            <span>{plan.patient}</span>
                            <span className="font-medium text-ink">{plan.total}</span>
                        </div>
                    </li>
                ))}
            </ul>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Link público</p>
                <p className="mt-1 font-mono text-ink">/orcamento/9F2CQ7…</p>
                <p className="mt-1 text-ink-muted">O paciente abre no celular e confirma o interesse.</p>
            </div>
        </div>
    );
}

export function Retornos() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <div className="flex items-center gap-2">
                <span className="rounded-full bg-ivory-deep px-3 py-1 text-[0.7rem] font-semibold text-ink">Hoje</span>
                <span className="px-3 py-1 text-[0.7rem] font-medium text-ink-muted">Calendário</span>
            </div>

            <div className="flex flex-wrap items-center gap-1.5">
                {['Em atraso 2', 'Docs pendentes 1', 'Orçamentos 3'].map((chip) => (
                    <span
                        key={chip}
                        className="rounded-full bg-ivory-deep px-2 py-0.5 text-[0.65rem] font-medium text-ink-muted"
                    >
                        {chip}
                    </span>
                ))}
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                    Retornos em atraso
                </p>
                <ul className="mt-2 space-y-1.5">
                    <li className="text-ink">Ana C. C. · Toxina Botulínica · 4 meses</li>
                    <li className="text-ink">M. R. S. · Preenchimento Labial · 12 meses</li>
                </ul>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Esta Semana</p>
                <p className="mt-2 text-ink">P. L. · Skinbooster · quinta-feira</p>
            </div>

            <p className="text-center text-[0.7rem] text-ink-muted">Próximos 30 dias · 5 retornos</p>
        </div>
    );
}

export function Documentos() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Documentos</p>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                    Termos do Paciente
                </p>
                <div className="mt-2 space-y-2">
                    <DocumentRow name="Anamnese" status="Assinada" tone="bg-emerald-100 text-emerald-700" />
                    <DocumentRow
                        name="Autorização de Uso de Imagem"
                        status="Pendente de assinatura"
                        tone="bg-amber-100 text-amber-700"
                    />
                    <DocumentRow
                        name="Contrato de Prestação de Serviços"
                        status="Assinado"
                        tone="bg-emerald-100 text-emerald-700"
                    />
                </div>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                    Termos de Procedimentos
                </p>
                <div className="mt-2 space-y-2">
                    <DocumentRow name="Toxina Botulínica" status="Assinado" tone="bg-emerald-100 text-emerald-700" />
                </div>
            </div>

            <p className="text-center text-[0.7rem] text-ink-muted">
                Cada documento assinado guarda seu código de verificação.
            </p>
        </div>
    );
}

function DocumentRow({ name, status, tone }: { name: string; status: string; tone: string }) {
    return (
        <div className="flex items-start justify-between gap-2">
            <span className="flex-1 text-ink">{name}</span>
            <span className={`shrink-0 self-start rounded-full px-2 py-0.5 text-[0.65rem] font-medium ${tone}`}>
                {status}
            </span>
        </div>
    );
}

export function Seguranca() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">
                Segurança e privacidade
            </p>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <div className="space-y-2.5">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                        <div className="flex items-start gap-3">
                            <svg
                                width="16"
                                height="16"
                                viewBox="0 0 24 24"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="2"
                                aria-hidden="true"
                                className="mt-0.5 shrink-0"
                            >
                                <path d="M12 2 4 6v6c0 5 3.4 8.4 8 10 4.6-1.6 8-5 8-10V6l-8-4Z" />
                                <path d="m9 12 2 2 4-4" />
                            </svg>
                            <span className="flex-1 text-ink">Autenticação em dois fatores</span>
                        </div>
                        <span className="shrink-0 self-start rounded-full bg-emerald-100 px-2 py-0.5 text-[0.65rem] font-medium text-emerald-700">
                            Ativa
                        </span>
                    </div>

                    <div className="flex items-start gap-3">
                        <svg
                            width="16"
                            height="16"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            aria-hidden="true"
                            className="mt-0.5 shrink-0"
                        >
                            <rect x="5" y="11" width="14" height="9" rx="2" />
                            <path d="M8 11V8a4 4 0 0 1 8 0v3" />
                        </svg>
                        <span className="flex-1 text-ink">Documentos assinados em armazenamento privado</span>
                    </div>

                    <div className="flex items-start gap-3">
                        <svg
                            width="16"
                            height="16"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            aria-hidden="true"
                            className="mt-0.5 shrink-0"
                        >
                            <circle cx="12" cy="12" r="9" />
                            <path d="M12 7v5l3 3" />
                        </svg>
                        <span className="flex-1 text-ink">Links de download curtos e com prazo</span>
                    </div>

                    <div className="flex items-start gap-3">
                        <svg
                            width="16"
                            height="16"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            aria-hidden="true"
                            className="mt-0.5 shrink-0"
                        >
                            <rect x="3" y="4" width="18" height="16" rx="2" />
                            <path d="M3 9h18M8 2v4M16 2v4" />
                        </svg>
                        <span className="flex-1 text-ink">
                            Guarda de 20 anos para o prontuário e 10 anos para contratos
                        </span>
                    </div>

                    <div className="flex items-start gap-3">
                        <svg
                            width="16"
                            height="16"
                            viewBox="0 0 24 24"
                            fill="none"
                            stroke="currentColor"
                            strokeWidth="2"
                            aria-hidden="true"
                            className="mt-0.5 shrink-0"
                        >
                            <circle cx="8" cy="15" r="3" />
                            <path d="M10.5 12.5 20 3M16 7l3 3M19 4l3 3" />
                        </svg>
                        <span className="flex-1 text-ink">Acesso ao beta por convite</span>
                    </div>
                </div>
            </div>

            <p className="text-center text-[0.7rem] text-ink-muted">Cada acesso e cada assinatura ficam registrados.</p>
        </div>
    );
}

export function Agenda() {
    return (
        <div className="space-y-3 p-4 text-[0.8rem] text-ink">
            <div className="flex items-center justify-between">
                <div>
                    <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-rose-deep">Hoje</p>
                    <p className="mt-0.5 font-semibold text-ink">Segunda, 21/09</p>
                </div>
                <span
                    className="flex size-7 shrink-0 items-center justify-center rounded-full bg-rose-deep text-white"
                    aria-hidden="true"
                >
                    <svg
                        width="13"
                        height="13"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth="2.4"
                        strokeLinecap="round"
                    >
                        <path d="M12 5v14M5 12h14" />
                    </svg>
                </span>
            </div>

            <div className="flex items-center gap-1.5 rounded-full bg-emerald-100 px-2.5 py-1 text-[0.7rem] font-medium text-emerald-700">
                <svg
                    width="12"
                    height="12"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="2.2"
                    strokeLinecap="round"
                    aria-hidden="true"
                >
                    <path d="M4 4v5h5M20 20v-5h-5" />
                    <path d="M20 9a8 8 0 0 0-14.7-3.5M4 15a8 8 0 0 0 14.7 3.5" />
                </svg>
                Google Agenda conectada
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <div className="flex gap-2">
                    <span className="w-1 shrink-0 rounded-full bg-emerald-500" />
                    <div className="min-w-0 flex-1">
                        <p className="tabular-nums font-medium text-ink">09:00 · 60 min</p>
                        <p className="text-ink">Ana C. C. · Toxina Botulínica</p>
                        <p className="mt-1 text-[0.7rem] font-medium text-emerald-700">Confirmado</p>
                    </div>
                </div>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <div className="flex gap-2">
                    <span className="w-1 shrink-0 rounded-full bg-amber-500" />
                    <div className="min-w-0 flex-1">
                        <p className="tabular-nums font-medium text-ink">10:30 · 45 min</p>
                        <p className="text-ink">M. R. S. · Preenchimento Labial</p>
                        <p className="mt-1 text-[0.7rem] font-medium text-amber-700">
                            Horário alterado no Google Agenda
                        </p>
                    </div>
                </div>
            </div>

            <div className="rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                <div className="flex gap-2">
                    <span className="w-1 shrink-0 rounded-full bg-ink/20" />
                    <div className="min-w-0 flex-1">
                        <p className="tabular-nums font-medium text-ink">14:00 · 30 min</p>
                        <p className="text-ink">P. L. · Avaliação</p>
                        <div className="mt-1.5 flex gap-1.5">
                            <span className="rounded-full bg-emerald-700 px-2 py-0.5 text-[0.65rem] font-medium text-white">
                                Compareceu
                            </span>
                            <span className="rounded-full bg-ivory-deep px-2 py-0.5 text-[0.65rem] font-medium text-ink">
                                Faltou
                            </span>
                        </div>
                    </div>
                </div>
            </div>

            <div>
                <p className="text-[0.65rem] font-semibold uppercase tracking-wider text-ink-muted">Amanhã, 22/09</p>
                <div className="mt-1.5 rounded-2xl bg-white p-3 ring-1 ring-ink/5">
                    <div className="flex items-center justify-between gap-2">
                        <p className="text-ink">L. S. · Retorno</p>
                        <div className="flex gap-1.5">
                            <span className="rounded-full bg-ivory-deep px-2 py-0.5 text-[0.65rem] font-medium text-ink">
                                Cancelar
                            </span>
                            <span className="rounded-full bg-emerald-700 px-2 py-0.5 text-[0.65rem] font-medium text-white">
                                Confirmar
                            </span>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    );
}
