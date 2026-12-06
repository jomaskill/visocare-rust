import type { ReactNode } from 'react';

import AppLayout from '@/layouts/app';

type Verdict = 'proxy-curinga' | 'sem-cabecalho' | 'coincide' | 'divergente';

interface Props {
    resolvedIp: string;
    cfConnectingIp: string | null;
    forwardedFor: string | null;
    remoteAddr: string | null;
    forwardedProto: string | null;
    scheme: string;
    host: string;
    trustedProxies: string;
    verdict: Verdict;
}

const tones = {
    danger: 'border-red-200 bg-red-50 text-red-700',
    success: 'border-green-300 bg-green-50 text-green-600',
    warning: 'border-yellow-400 bg-yellow-50 text-yellow-700',
};

export default function Network(props: Props) {
    const rows: [string, string | null][] = [
        ['request()->ip()', props.resolvedIp],
        ['CF-Connecting-IP', props.cfConnectingIp],
        ['X-Forwarded-For', props.forwardedFor],
        ['REMOTE_ADDR', props.remoteAddr],
        ['X-Forwarded-Proto', props.forwardedProto],
        ['scheme', props.scheme],
        ['host', props.host],
        ['TRUSTED_PROXIES', props.trustedProxies],
    ];

    return (
        <AppLayout current="painel">
            <div className="max-w-2xl space-y-6 px-4 py-6 lg:px-0">
                <div>
                    <h1 className="text-xl font-semibold text-[#2C2C2C]">Diagnóstico de rede</h1>
                    <p className="mt-0.5 text-sm text-zinc-400">
                        Compare o IP que o app registra com o IP que a Cloudflare informa. Abra esta página pelo
                        celular, fora do Wi-Fi da clínica.
                    </p>
                </div>

                <p className="text-xs text-zinc-400" data-testid="verdict">
                    Verificação: <span className="font-mono">{props.verdict}</span>
                </p>

                <VerdictCallout verdict={props.verdict} />

                <div className="rounded-2xl border border-zinc-100 bg-white px-4 py-3 shadow-sm">
                    <dl className="divide-y divide-zinc-100">
                        {rows.map(([label, value]) => (
                            <div key={label} className="flex items-center justify-between gap-4 py-2">
                                <dt className="text-sm text-zinc-400">{label}</dt>
                                <dd className="font-mono text-sm text-[#2C2C2C]">{value ?? '— ausente —'}</dd>
                            </div>
                        ))}
                    </dl>
                </div>
            </div>
        </AppLayout>
    );
}

function VerdictCallout({ verdict }: { verdict: Verdict }) {
    switch (verdict) {
        case 'proxy-curinga':
            return (
                <Callout
                    tone="danger"
                    heading="TRUSTED_PROXIES=* está ativo: qualquer requisição pode forjar o IP registrado como evidência."
                >
                    Nunca use `*` em produção — mesmo que o IP acima pareça correto. Substitua por
                    `cloudflare,&lt;CIDR&gt;` na Laravel Cloud e faça o redeploy.
                </Callout>
            );
        case 'coincide':
            return <Callout tone="success" heading="OK: request()->ip() coincide com CF-Connecting-IP" />;
        case 'divergente':
            return (
                <Callout tone="danger" heading="DIVERGENTE: o app está registrando o IP do proxy.">
                    Correção esperada: adicione a faixa (CIDR) do endereço REMOTE_ADDR acima à variável TRUSTED_PROXIES
                    como `cloudflare,&lt;CIDR&gt;` na Laravel Cloud, faça o redeploy e reabra esta página. Nunca use
                    `*`.
                </Callout>
            );
        default:
            return (
                <Callout
                    tone="warning"
                    heading="Sem CF-Connecting-IP: esta requisição não passou pela Cloudflare (acesso local ou direto ao origin)."
                />
            );
    }
}

function Callout({ tone, heading, children }: { tone: keyof typeof tones; heading: string; children?: ReactNode }) {
    return (
        <div className={`flex rounded-xl border p-2 ${tones[tone]}`}>
            <div className="flex flex-1 flex-col justify-center gap-2 py-2 ps-2 pe-3">
                <div className="text-sm font-medium">{heading}</div>
                {children && <div className="text-sm">{children}</div>}
            </div>
        </div>
    );
}
