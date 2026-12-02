import LandingLayout from '../layouts/landing';

interface Props {
    version: string;
    controllerName: string;
    controllerDocument: string;
    controllerAddress: string;
    contactEmail: string;
    uninvitedRetentionMonths: number;
    afterInviteExpiryRetentionMonths: number;
}

export default function Privacy({
    version,
    controllerName,
    controllerDocument,
    controllerAddress,
    contactEmail,
    uninvitedRetentionMonths,
    afterInviteExpiryRetentionMonths,
}: Props) {
    return (
        <LandingLayout>
            <article className="mx-auto max-w-prose px-4 py-12 sm:px-6 sm:py-16">
                <h1 className="text-3xl font-bold text-ink sm:text-4xl">Política de privacidade</h1>

                <p className="mt-2 text-sm text-ink-muted">Versão {version}</p>

                <Section id="controlador" title="Quem é o controlador">
                    <p className="mt-3 leading-relaxed text-ink-muted">{controllerName}</p>
                    {controllerDocument && <p className="mt-1 leading-relaxed text-ink-muted">{controllerDocument}</p>}
                    <p className="mt-1 leading-relaxed text-ink-muted">{controllerAddress}</p>
                </Section>

                <Section id="dados" title="Quais dados coletamos">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Visitar esta página não coleta nenhum dado pessoal e usa apenas o cookie de sessão de que o
                        framework precisa para funcionar.
                    </p>
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Ao entrar na lista de espera, coletamos nome, WhatsApp, e-mail, profissão e, opcionalmente, o
                        interesse em confirmações e lembretes via WhatsApp. Também registramos o momento do
                        consentimento, o endereço IP e o navegador usados, como prova do consentimento (LGPD art. 8º, §
                        2º).
                    </p>
                </Section>

                <Section id="finalidade" title="Para que usamos os dados">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Usamos seu nome, WhatsApp, e-mail e profissão só para enviar o convite do beta e avisos sobre o
                        VisoCare.
                    </p>
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Não usamos seus dados para marketing de terceiros nem vendemos dados.
                    </p>
                </Section>

                <Section id="base-legal" title="Base legal">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        O contato com quem entra na lista de espera se apoia no seu consentimento (LGPD art. 7º, I). A
                        prova de consentimento — data e hora, IP e navegador — é guardada com base no art. 8º, § 2º da
                        LGPD.
                    </p>
                </Section>

                <Section id="retencao" title="Por quanto tempo guardamos">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Leads nunca convidados são apagados após {uninvitedRetentionMonths} meses.
                    </p>
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Leads convidados que não se cadastraram são apagados {afterInviteExpiryRetentionMonths} meses
                        depois de o convite expirar.
                    </p>
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Revogar o consentimento a qualquer momento apaga o lead.
                    </p>
                </Section>

                <Section id="compartilhamento" title="Com quem compartilhamos">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Compartilhamos dados apenas com os provedores de infraestrutura necessários para operar o site
                        (hospedagem e rede). O acesso é restrito à equipe do VisoCare.
                    </p>
                </Section>

                <Section id="cookies" title="Cookies">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Usamos apenas os cookies de sessão e CSRF que o framework exige para funcionar. Não usamos
                        cookies de analytics nem pixels de rastreamento.
                    </p>
                </Section>

                <Section id="direitos" title="Seus direitos">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Nos termos do art. 18 da LGPD, você pode solicitar por e-mail, gratuitamente: confirmação da
                        existência de tratamento, acesso aos dados, correção de dados incompletos ou desatualizados,
                        anonimização, bloqueio ou eliminação de dados, portabilidade, informação sobre com quem
                        compartilhamos seus dados e revogação do consentimento.
                    </p>
                </Section>

                <Section id="contato" title="Contato">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        <a href={`mailto:${contactEmail}`} className="text-rose-deep underline underline-offset-4">
                            {contactEmail}
                        </a>
                    </p>
                    <p className="mt-1 leading-relaxed text-ink-muted">{controllerAddress}</p>
                </Section>

                <Section id="pacientes" title="Dados de pacientes no aplicativo">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Os dados de pacientes dentro do aplicativo são tratados segundo os termos apresentados no
                        próprio aplicativo e sob a responsabilidade do(a) profissional que o utiliza. Esta página trata
                        do site e da lista de espera.
                    </p>
                </Section>

                <Section id="agenda-google" title="Google Agenda">
                    <p className="mt-3 leading-relaxed text-ink-muted">
                        Profissionais que conectam sua conta Google no aplicativo enviam, para um calendário dedicado
                        chamado &quot;VisoCare&quot;, o nome do paciente, o procedimento (ou tipo de visita), data,
                        horário e duração de cada agendamento. Nenhum outro dado do paciente — CPF, telefone, endereço,
                        anotações clínicas, fotos, marcações, valores ou informações de assinatura — é enviado ao
                        Google. Essa conexão é opcional e feita pelo profissional; desconectar apaga o calendário
                        &quot;VisoCare&quot; da conta Google conectada.
                    </p>
                </Section>
            </article>
        </LandingLayout>
    );
}

function Section({ id, title, children }: { id: string; title: string; children: React.ReactNode }) {
    return (
        <section id={id} aria-labelledby={`${id}-titulo`} className="mt-10">
            <h2 id={`${id}-titulo`} className="text-xl font-semibold text-ink">
                {title}
            </h2>
            {children}
        </section>
    );
}
