import { Link, usePage } from '@inertiajs/react';

import { Band, BentoTile, MockupFrame } from '../components/landing/chrome';
import {
    Agenda,
    Assinatura,
    Documentos,
    Orcamentos,
    ProcedimentosFotos,
    Prontuario,
    Retornos,
    Seguranca,
} from '../components/landing/mockups';
import WaitlistForm, { type Profession } from '../components/landing/waitlist-form';
import LandingLayout from '../layouts/landing';

interface Props {
    professions: Profession[];
    formToken: string;
}

export default function Landing({ professions, formToken }: Props) {
    const { authenticated } = usePage<{ authenticated: boolean }>().props;

    return (
        <LandingLayout stickyCta={authenticated ? undefined : <StickyCta />}>
            <section aria-labelledby="hero-titulo" className="px-4 py-12 sm:px-6 sm:py-16 lg:py-24">
                <div className="mx-auto max-w-6xl lg:grid lg:grid-cols-[1.2fr_1fr] lg:items-center lg:gap-12">
                    <div>
                        <p className="text-xs font-semibold uppercase tracking-[0.2em] text-rose-deep">
                            Prontuário · Fotos · Assinatura eletrônica
                        </p>

                        <h1
                            id="hero-titulo"
                            className="mt-4 text-3xl font-bold leading-tight text-ink sm:text-4xl lg:text-5xl"
                        >
                            Cada procedimento documentado e assinado pelo paciente — direto do celular.
                        </h1>

                        <p className="mt-4 text-base leading-relaxed text-ink-muted sm:text-lg">
                            Prontuário, fotos e assinatura eletrônica avançada com trilha de evidências e verificação
                            pública. Se alguém questionar, você mostra o que foi registrado.
                        </p>

                        <p className="mt-3 text-sm text-ink-muted">
                            Feito para quem atende sozinho(a): dentistas de harmonização orofacial, biomédicos(as) e
                            enfermeiros(as) estetas.
                        </p>

                        <div className="mt-8 flex flex-wrap items-center gap-4">
                            {authenticated ? (
                                <Link
                                    href="/inicio"
                                    className="inline-flex min-h-12 items-center justify-center rounded-full bg-rose-deep px-6 font-semibold text-white"
                                >
                                    Acessar pacientes
                                </Link>
                            ) : (
                                <a
                                    href="#lista-de-espera"
                                    className="inline-flex min-h-12 items-center justify-center rounded-full bg-rose-deep px-6 font-semibold text-white"
                                >
                                    Entrar na lista de espera
                                </a>
                            )}
                            <a
                                href="#como-funciona"
                                className="inline-flex min-h-12 items-center justify-center rounded-full px-4 font-medium text-ink underline-offset-4 hover:underline"
                            >
                                Ver como funciona
                            </a>
                        </div>

                        <p className="mt-3 text-xs text-ink-muted">Beta fechado · acesso por convite</p>
                    </div>

                    <MockupFrame
                        label="Ilustração da tela de verificação de assinatura do VisoCare: documento íntegro, profissional responsável com registro no conselho, signatário com dados mascarados e código de verificação público"
                        className="mt-10 lg:mt-0"
                    >
                        <Assinatura />
                    </MockupFrame>
                </div>
            </section>

            <Trust />
            <Showcase />

            <section id="como-funciona" aria-labelledby="como-funciona-titulo" className="px-4 py-12 sm:px-6">
                <h2 id="como-funciona-titulo" className="mx-auto max-w-6xl text-2xl font-bold text-ink">
                    Como funciona
                </h2>
                <HowItWorks />
            </section>

            <Evidence />
            <ComingSoon />
            <Faq />
            <Beta authenticated={authenticated} />

            <section
                id="lista-de-espera"
                aria-labelledby="lista-de-espera-titulo"
                className="px-4 py-16 sm:px-6 sm:py-24"
            >
                <div className="mx-auto grid max-w-6xl gap-10 lg:grid-cols-[minmax(0,1fr)_minmax(0,32rem)] lg:items-start lg:gap-16">
                    <div className="lg:sticky lg:top-8">
                        <h2 id="lista-de-espera-titulo" className="text-2xl font-bold text-ink sm:text-3xl">
                            Lista de espera
                        </h2>
                        <p className="mt-3 max-w-md text-base leading-relaxed text-ink-muted">
                            O beta é fechado e os convites saem em ordem de chegada. Deixe seu contato e avisamos quando
                            abrir a sua vaga.
                        </p>

                        <ul className="mt-6 space-y-3 text-sm text-ink-muted">
                            <Bullet>Convite enviado pelo WhatsApp; se não der certo, por e-mail.</Bullet>
                            <Bullet>Sem cartão e sem compromisso: você só entra na fila do beta.</Bullet>
                            <Bullet>
                                Seus dados ficam só com a gente, conforme a{' '}
                                <Link href="/privacidade" className="text-rose-deep underline underline-offset-4">
                                    Política de privacidade
                                </Link>
                                .
                            </Bullet>
                        </ul>
                    </div>

                    <div className="rounded-3xl bg-white p-6 ring-1 ring-ink/10 shadow-[0_20px_50px_-30px_rgba(28,22,20,0.4)] sm:p-8">
                        <WaitlistForm professions={professions} formToken={formToken} />
                    </div>
                </div>
            </section>
        </LandingLayout>
    );
}

function Bullet({ children }: { children: React.ReactNode }) {
    return (
        <li className="flex gap-3">
            <span
                aria-hidden="true"
                className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full bg-rose-deep/10 text-rose-deep"
            >
                <svg
                    width="12"
                    height="12"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="3"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                >
                    <path d="m5 12 5 5L20 7" />
                </svg>
            </span>
            <p>{children}</p>
        </li>
    );
}

function StickyCta() {
    return (
        <>
            <div aria-hidden="true" className="h-20 lg:hidden" />

            <div
                id="cta-fixo"
                className="fixed inset-x-0 bottom-0 z-40 border-t border-ink/10 bg-ivory/95 px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] lg:hidden"
            >
                <a
                    href="#lista-de-espera"
                    className="flex min-h-12 w-full items-center justify-center rounded-full bg-rose-deep px-6 font-semibold text-white"
                >
                    Entrar na lista de espera
                </a>
                <p className="mt-1 text-center text-xs text-ink-muted">Beta fechado · por convite</p>
            </div>
        </>
    );
}

const mechanisms = [
    {
        title: 'Assinatura eletrônica avançada',
        body: 'Seguimos o padrão descrito no art. 4º, II, da Lei 14.063/2020: vínculo unívoco com o signatário, controle exclusivo e detecção de qualquer alteração posterior.',
        icon: 'M16.862 4.487l1.687-1.688a1.875 1.875 0 112.652 2.652L10.582 16.07a4.5 4.5 0 01-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 011.13-1.897l8.932-8.931z',
    },
    {
        title: 'Trilha de evidências',
        body: 'Cada assinatura registra identidade conferida, IP e dispositivo, data e hora com fuso.',
        icon: 'M12 6v6l4 2m6-2a10 10 0 11-20 0 10 10 0 0120 0z',
    },
    {
        title: 'Verificação pública',
        body: 'Qualquer pessoa com o documento confere a integridade do arquivo em /verificar, sem acesso a dados de saúde.',
        icon: 'M9 12.75L11.25 15 15 9.75M21 12c0 4.556-3.09 8.352-7.286 9.478a2.25 2.25 0 01-1.428 0C8.09 20.352 5 16.556 5 12V6.05a1.5 1.5 0 011.24-1.475 34.14 34.14 0 0111.52 0A1.5 1.5 0 0119 6.05V12z',
    },
    {
        title: 'LGPD',
        body: 'Finalidade, retenção e direitos do titular descritos na Política de privacidade.',
        icon: 'M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l4.414 4.414a1 1 0 01.293.707V19a2 2 0 01-2 2z',
    },
    {
        title: 'Acesso protegido',
        body: 'Autenticação em dois fatores e documentos assinados em armazenamento privado.',
        icon: 'M16.5 10.5V6.75a4.5 4.5 0 10-9 0v3.75m-.75 11.25h10.5a2.25 2.25 0 002.25-2.25v-6.75a2.25 2.25 0 00-2.25-2.25H6.75a2.25 2.25 0 00-2.25 2.25v6.75a2.25 2.25 0 002.25 2.25z',
    },
];

function Trust() {
    return (
        <Band id="mecanismos" labelledBy="mecanismos-titulo">
            <h2 id="mecanismos-titulo" className="text-2xl font-bold text-ink sm:text-3xl">
                Mecanismos verificáveis
            </h2>
            <p className="mt-2 text-base text-ink-muted">O que sustenta cada documento assinado no VisoCare.</p>

            <ul className="mt-8 grid gap-4 sm:grid-cols-2 lg:grid-cols-5">
                {mechanisms.map((mechanism) => (
                    <li key={mechanism.title} className="rounded-2xl bg-white/60 p-5 ring-1 ring-ink/10">
                        <svg
                            aria-hidden="true"
                            className="size-5 text-rose-deep"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                            strokeWidth="1.5"
                        >
                            <path strokeLinecap="round" strokeLinejoin="round" d={mechanism.icon} />
                        </svg>
                        <p className="mt-3 text-base font-bold text-rose-deep">{mechanism.title}</p>
                        <p className="mt-1 text-sm leading-relaxed text-ink-muted">{mechanism.body}</p>
                    </li>
                ))}
            </ul>
        </Band>
    );
}

function Showcase() {
    return (
        <Band id="recursos" tone="soft" reveal labelledBy="recursos-titulo">
            <h2 id="recursos-titulo" className="text-2xl font-semibold text-ink sm:text-3xl">
                O que o VisoCare já faz
            </h2>
            <p className="mt-3 max-w-2xl text-base leading-relaxed text-ink-muted">
                Oito áreas que já estão no beta. As telas abaixo são ilustrações do produto, sem dados de paciente.
            </p>

            <div className="mt-10 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
                <BentoTile
                    className="sm:col-span-2 lg:col-span-3"
                    variant="feature"
                    title="Assinatura eletrônica e verificação pública"
                    body="Envie o termo por link ou assine na cadeira. Cada documento assinado ganha um código público que qualquer pessoa confere em /verificar, sem acesso a dados de saúde — junto ao nome do profissional responsável e ao seu registro no conselho (CRO, CRM, COREN ou CRBM)."
                    mockupLabel="Ilustração da tela de verificação pública de assinatura"
                >
                    <Assinatura />
                </BentoTile>

                <BentoTile
                    title="Prontuário e pacientes"
                    screenTitle="Prontuário"
                    body="Cadastro com CPF validado, endereço, anamnese e autorização de uso de imagem — tudo em uma linha do tempo por paciente."
                    mockupLabel="Ilustração da tela de prontuário do paciente"
                >
                    <Prontuario />
                </BentoTile>

                <BentoTile
                    title="Procedimentos e fotos"
                    screenTitle="Procedimento"
                    body="Fotos de antes, marcação, depois e retorno de 15 dias, organizadas por procedimento e comparáveis lado a lado. Ajuda a registrar a autorização de uso de imagem que o CFO exige (Res. 196/2019)."
                    mockupLabel="Ilustração da tela de documentação fotográfica de procedimentos"
                >
                    <ProcedimentosFotos />
                </BentoTile>

                <BentoTile
                    title="Orçamentos com link público"
                    screenTitle="Orçamentos"
                    body="Monte o orçamento, envie um link público e acompanhe a situação: rascunho, enviado, aprovado ou rejeitado."
                    mockupLabel="Ilustração da tela de orçamentos visuais"
                >
                    <Orcamentos />
                </BentoTile>

                <BentoTile
                    title="Retornos e o dia de hoje"
                    screenTitle="Hoje"
                    body="Veja quem está em atraso, quem retorna esta semana e o que vence nos próximos 30 dias, a partir da data de cada procedimento."
                    mockupLabel="Ilustração da tela de retornos e do dia de hoje"
                >
                    <Retornos />
                </BentoTile>

                <BentoTile
                    title="Central de documentos"
                    screenTitle="Documentos"
                    body="Anamnese, autorização de uso de imagem, contratos e termos de procedimento, cada um com sua versão e sua situação de assinatura."
                    mockupLabel="Ilustração da tela de central de documentos"
                >
                    <Documentos />
                </BentoTile>

                <BentoTile
                    title="Segurança e privacidade"
                    screenTitle="Segurança"
                    body="Autenticação em dois fatores, documentos assinados em armazenamento privado e links de download com prazo."
                    mockupLabel="Ilustração da tela de segurança e privacidade"
                >
                    <Seguranca />
                </BentoTile>

                <BentoTile
                    className="sm:col-span-2 lg:col-span-3"
                    variant="feature"
                    title="Agenda integrada ao Google Agenda"
                    screenTitle="Agenda"
                    body="Marque consultas no app e veja tudo sincronizado nos dois sentidos com o seu Google Agenda, em um calendário próprio do VisoCare. Confirme os horários, marque quem compareceu ou faltou e abra o registro do procedimento a partir da consulta. Do paciente, o Google recebe só o nome e o procedimento, com data, horário e duração."
                    mockupLabel="Ilustração da tela de agenda sincronizada com o Google Agenda"
                >
                    <Agenda />
                </BentoTile>
            </div>
        </Band>
    );
}

const steps = [
    {
        title: 'Cadastre o paciente na primeira consulta',
        body: 'CPF, contato, endereço e anamnese preenchidos no próprio celular. A autorização de uso de imagem entra junto, assinada pelo paciente.',
    },
    {
        title: 'Registre o procedimento na cadeira',
        body: 'Título, categoria, data, observações e valor; as fotos de antes, marcação e depois; e o retorno esperado. Leva o tempo de tirar as fotos.',
    },
    {
        title: 'Envie para assinar e guarde a evidência',
        body: 'Termo de consentimento, anamnese ou contrato por link de assinatura ou no seu próprio aparelho. O documento assinado é arquivado uma única vez, com resumo criptográfico e código público de verificação.',
    },
];

function HowItWorks() {
    return (
        <div className="mx-auto mt-8 w-full max-w-4xl">
            <p className="text-base leading-relaxed text-ink-muted sm:text-lg">
                Sem secretária e sem computador na sala: os três passos acontecem no seu celular, com o paciente na
                cadeira.
            </p>

            <ol className="mt-8 list-none space-y-6">
                {steps.map((step, index) => (
                    <li key={step.title} className="flex gap-4">
                        <span className="grid size-9 shrink-0 place-items-center rounded-full bg-rose-deep font-semibold text-white">
                            {index + 1}
                        </span>
                        <div>
                            <h3 className="text-lg font-bold text-ink">{step.title}</h3>
                            <p className="mt-1 text-base leading-relaxed text-ink-muted">{step.body}</p>
                        </div>
                    </li>
                ))}
            </ol>
        </div>
    );
}

const evidence = [
    {
        term: 'Aceite do meio eletrônico',
        description:
            'O texto exato aceito pelo paciente e a versão desse texto. O profissional mantém um aceite permanente na conta.',
    },
    {
        term: 'Identidade conferida',
        description:
            'Documento oficial com foto conferido no consultório, ou desafio de CPF e data de nascimento no link de assinatura.',
    },
    {
        term: 'Quem assinou e em que papel',
        description: 'Paciente, profissional responsável, testemunha ou responsável legal.',
    },
    {
        term: 'Registro profissional do responsável',
        description:
            'O conselho e o número de registro do profissional responsável — CRO, CRM, COREN ou CRBM — gravados na evidência e exibidos na verificação pública.',
    },
    {
        term: 'Forma de assinatura',
        description:
            'Presencial no dispositivo da clínica, por link de assinatura, ou em sessão autenticada do profissional.',
    },
    { term: 'IP e dispositivo', description: 'O endereço IP e o navegador de quem assinou, no momento da assinatura.' },
    { term: 'Data e hora com fuso', description: 'O horário legal em America/Sao_Paulo e o correspondente em UTC.' },
    {
        term: 'Resumo criptográfico do arquivo',
        description:
            'O PDF é gerado e arquivado uma única vez; o hash SHA-256 e o tamanho em bytes ficam registrados com ele.',
    },
    {
        term: 'Código de verificação público',
        description:
            'Um código no formato XXXX-XXXX-XXXX que qualquer pessoa com o documento confere em /verificar, sem acesso a dados de saúde.',
    },
    {
        term: 'Versão do documento',
        description: 'A versão do modelo assinado e, quando houver, o registro anterior que ele substitui.',
    },
];

function Evidence() {
    return (
        <Band id="o-que-fica-registrado" tone="dark" reveal labelledBy="o-que-fica-registrado-titulo">
            <h2 id="o-que-fica-registrado-titulo" className="text-2xl font-bold text-ivory sm:text-3xl">
                O que fica registrado em cada assinatura
            </h2>
            <p className="mt-2 text-base text-ivory/80">
                Nada aqui é promessa: é o que o sistema grava no instante em que alguém assina.
            </p>

            <dl className="mt-8 grid gap-6 sm:grid-cols-2">
                {evidence.map((item) => (
                    <div key={item.term}>
                        <dt className="font-bold text-rose">{item.term}</dt>
                        <dd className="mt-1 text-sm leading-relaxed text-ivory/90">{item.description}</dd>
                    </div>
                ))}
            </dl>

            <div aria-hidden="true" className="mt-10 h-px w-16 bg-rose" />

            <p className="mt-6 max-w-3xl text-sm leading-relaxed text-ivory/80">
                Assinatura eletrônica avançada: seguimos o padrão descrito no art. 4º, II, da Lei 14.063/2020 — vínculo
                unívoco com o signatário, controle exclusivo e detecção de qualquer alteração posterior. Essa lei trata
                das interações com o poder público; entre profissional e paciente, o que vale é o aceite expresso do
                meio eletrônico pelas duas partes (MP 2.200-2/2001, art. 10, § 2º). Não usamos token nem certificado
                emitido por autoridade certificadora. Construída para ser defendida se questionada: você mostra o que
                foi registrado.
            </p>
        </Band>
    );
}

function ComingSoon() {
    return (
        <Band id="em-breve" tone="soft" reveal labelledBy="em-breve-titulo">
            <div className="flex flex-wrap items-center gap-3">
                <h2 id="em-breve-titulo" className="text-2xl font-bold text-ink sm:text-3xl">
                    Em breve
                </h2>
                <span className="rounded-full border border-dashed border-rose-deep/60 px-3 py-1 text-xs font-semibold uppercase tracking-wide text-rose-deep">
                    Em desenvolvimento
                </span>
            </div>

            <p className="mt-2 text-base text-ink-muted">
                Ainda não está no beta. Estamos construindo, e quem estiver na lista testa primeiro.
            </p>

            <div className="mt-8 rounded-3xl border-2 border-dashed border-ink/20 bg-transparent p-6">
                <div className="max-w-xl">
                    <h3 className="text-lg font-bold text-ink">Lembretes de retorno</h3>
                    <p className="mt-1 text-sm leading-relaxed text-ink-muted">
                        Aviso quando o intervalo do procedimento estiver terminando.
                    </p>
                </div>
            </div>

            <p className="mt-6 text-sm text-ink-muted">
                Em desenvolvimento — ainda não disponível no beta. Sem data anunciada.
            </p>
        </Band>
    );
}

const questions: { question: string; answer: React.ReactNode }[] = [
    {
        question: 'A assinatura eletrônica do VisoCare tem validade entre as partes?',
        answer: 'Entre as partes, a validade se apoia na aceitação do meio eletrônico (MP 2.200-2/2001, art. 10, § 2º). O VisoCare registra as evidências — identidade conferida, aceite das duas partes, data e hora com fuso, IP, hash SHA-256 do PDF arquivado e código de verificação público — para que você demonstre autoria e integridade se for questionado(a). Não usamos token nem certificado emitido por autoridade certificadora. Seguimos o padrão de assinatura avançada descrito no art. 4º, II, da Lei 14.063/2020 — com dois limites que preferimos deixar claros: a identidade vem de documento oficial com foto conferido no consultório ou de um desafio de CPF e data de nascimento no link, não de biometria; e o padrão vale para o que é assinado dentro do VisoCare, então documentos anteriores, importados e resumidos depois, não recebem esse padrão.',
    },
    {
        question: 'Preciso de token ou de certificado emitido por autoridade certificadora?',
        answer: 'Não. O VisoCare usa outro meio de comprovação de autoria e integridade, admitido pelas partes (MP 2.200-2/2001, art. 10, § 2º), e segue o padrão de assinatura avançada descrito no art. 4º, II, da Lei 14.063/2020: vínculo unívoco com o signatário, controle exclusivo e detecção de qualquer alteração posterior.',
    },
    {
        question: 'E se o paciente disser que não assinou?',
        answer: 'Você abre o registro daquele documento e mostra o que foi armazenado: conferência de identidade, canal de assinatura, IP e dispositivo, data e hora com fuso, o texto aceito e sua versão, e o hash criptográfico do arquivo. Qualquer pessoa que tenha o documento pode conferir a integridade em /verificar. Construída para ser defendida se questionada: você mostra o que foi registrado.',
    },
    {
        question: 'Onde ficam os dados? Atende à LGPD?',
        answer: (
            <>
                Os documentos assinados ficam em armazenamento privado, acessível apenas por links de curta duração;
                fotos e planos de tratamento ficam em armazenamento separado. A conta usa autenticação em dois fatores.
                Finalidade, base legal, retenção e os direitos do titular estão na{' '}
                <Link href="/privacidade" className="underline underline-offset-4 hover:text-rose-deep">
                    Política de privacidade
                </Link>
                . Guarda de 20 anos para o prontuário (Lei 13.787/2018, art. 6º; Resolução CFO-91/2009) e 10 anos para
                contratos.
            </>
        ),
    },
    {
        question: 'Funciona só no celular?',
        answer: 'Funciona no navegador do celular e também no computador; foi pensado primeiro para o celular porque é o aparelho que está com você na cadeira.',
    },
    {
        question: 'Quanto custa?',
        answer: 'O beta é fechado e gratuito. O preço será definido junto com quem usar o beta. Sem cobrança e sem cartão durante o beta.',
    },
    {
        question: 'Por que preciso de convite?',
        answer: 'Os convites saem em lotes pequenos, na ordem da lista, para que cada grupo receba suporte de perto. Não há cadastro aberto.',
    },
    {
        question: 'Tem agenda e envio pelo WhatsApp?',
        answer: 'Agenda, sim: ela já está no beta. Você marca as consultas no VisoCare e, ao conectar o Google Agenda em Configurações, tudo fica sincronizado nos dois sentidos em um calendário próprio do VisoCare na sua conta Google. Envio pelo WhatsApp, não: o VisoCare nunca manda mensagens em seu nome. Na lista do próximo dia com consultas, um atalho abre o seu WhatsApp com a mensagem de confirmação pronta, e quem envia é você — o mesmo vale para o link de assinatura. Lembretes de retorno ainda estão em desenvolvimento.',
    },
    {
        question: 'Sou biomédico(a) ou enfermeiro(a) esteta. Serve para mim?',
        answer: 'Sim. O prontuário, as fotos e os termos seguem o procedimento, não a profissão. No cadastro, você informa o seu conselho — CRO, CRM, COREN ou CRBM — e o seu registro acompanha os documentos gerados e a verificação pública das assinaturas. Os exemplos desta página usam harmonização orofacial porque os dentistas foram o primeiro grupo a testar.',
    },
    {
        question: 'Consigo exportar meus dados se eu sair?',
        answer: 'Você exporta o PDF do prontuário por paciente, os documentos assinados e os orçamentos em PDF. Hoje não há exportação em lote.',
    },
];

function Faq() {
    return (
        <Band id="perguntas" reveal labelledBy="perguntas-titulo">
            <h2 id="perguntas-titulo" className="text-2xl font-bold text-ink sm:text-3xl">
                Perguntas frequentes
            </h2>

            <div className="mt-8 divide-y divide-ink/10">
                {questions.map((item, index) => (
                    <details key={item.question} className="group" open={index === 0}>
                        <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between gap-4 py-4 text-left font-medium text-ink marker:content-[''] [&::-webkit-details-marker]:hidden">
                            <span>{item.question}</span>
                            <svg
                                aria-hidden="true"
                                className="size-5 shrink-0 text-ink-muted transition-transform duration-200 group-open:rotate-180"
                                viewBox="0 0 20 20"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.5"
                            >
                                <path strokeLinecap="round" strokeLinejoin="round" d="m5 7.5 5 5 5-5" />
                            </svg>
                        </summary>
                        <p className="pb-5 text-sm leading-relaxed text-ink-muted">{item.answer}</p>
                    </details>
                ))}
            </div>
        </Band>
    );
}

function Beta({ authenticated }: { authenticated: boolean }) {
    return (
        <Band id="beta" tone="dark" reveal labelledBy="beta-titulo">
            <div className="mx-auto max-w-2xl text-center">
                <h2 id="beta-titulo" className="text-2xl font-bold text-ivory sm:text-3xl">
                    Beta fechado e gratuito
                </h2>

                <p className="mt-4 text-base leading-relaxed text-ivory/90 sm:text-lg">
                    O VisoCare está em beta fechado e gratuito. Entramos em contato por WhatsApp quando abrir uma vaga.
                    O preço será definido junto com quem usar o beta.
                </p>

                <p className="mt-3 text-sm leading-relaxed text-ivory/70">
                    Os convites saem em lotes pequenos, na ordem da lista. Não há cartão nem cobrança durante o beta.
                </p>

                <div className="mt-8 flex flex-col items-center gap-3">
                    {authenticated ? (
                        <Link
                            href="/inicio"
                            className="inline-flex min-h-12 items-center justify-center rounded-full bg-rose px-6 font-semibold text-ink"
                        >
                            Acessar pacientes
                        </Link>
                    ) : (
                        <a
                            href="#lista-de-espera"
                            className="inline-flex min-h-12 items-center justify-center rounded-full bg-rose px-6 font-semibold text-ink"
                        >
                            Entrar na lista de espera
                        </a>
                    )}

                    <p className="text-xs text-ivory/70">Beta fechado · acesso por convite</p>
                </div>
            </div>
        </Band>
    );
}
