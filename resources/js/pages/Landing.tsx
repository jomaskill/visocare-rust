import { Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useState } from 'react';

import FaceComparison from '../components/landing/face-comparison';
import {
    Agenda,
    Documentos,
    Orcamentos,
    ProcedimentosFotos,
    Prontuario,
    Retornos,
    Seguranca,
} from '../components/landing/mockups';
import Screen from '../components/landing/screen';
import SignedDocument from '../components/landing/signed-document';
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
            <Hero authenticated={authenticated} />
            <Signature />
            <Features />
            <HowItWorks />
            <Evidence />
            <Faq />
            <Waitlist professions={professions} formToken={formToken} />
        </LandingLayout>
    );
}

const sectionTitle = 'text-3xl font-semibold tracking-tight text-balance sm:text-4xl lg:text-5xl lg:leading-[1.05]';

function Hero({ authenticated }: { authenticated: boolean }) {
    const primary =
        'inline-flex min-h-13 items-center justify-center rounded-md bg-wine px-6 font-semibold text-white transition-colors hover:bg-ink';

    return (
        <section id="inicio" aria-labelledby="hero-titulo" className="bg-blush lg:grid lg:grid-cols-2">
            <div className="flex flex-col justify-center px-5 py-12 sm:px-8 sm:py-16 lg:py-12 xl:py-20 lg:pr-12 lg:pl-[max(2rem,calc((100vw-80rem)/2+2rem))]">
                <h1
                    id="hero-titulo"
                    className="text-[2.6rem] leading-[1.02] font-semibold tracking-[-0.035em] text-balance text-ink sm:text-6xl lg:text-5xl xl:text-[4.25rem]"
                >
                    Cada procedimento documentado e assinado pelo paciente, direto do celular.
                </h1>

                <p className="mt-6 max-w-lg text-lg leading-relaxed text-ink/85">
                    Prontuário, fotos e assinatura eletrônica avançada com trilha de evidências e verificação pública.
                    Se alguém questionar, você mostra o que foi registrado.
                </p>

                <div className="mt-8 flex flex-wrap items-center gap-x-6 gap-y-3">
                    {authenticated ? (
                        <Link href="/inicio" className={primary}>
                            Acessar pacientes
                        </Link>
                    ) : (
                        <a href="#lista-de-espera" className={primary}>
                            Entrar na lista de espera
                        </a>
                    )}
                    <a
                        href="#como-funciona"
                        className="inline-flex min-h-12 items-center font-medium text-ink underline decoration-ink/30 underline-offset-4 hover:decoration-ink"
                    >
                        Ver como funciona
                    </a>
                </div>

                <p className="mt-8 max-w-lg text-sm leading-relaxed text-ink/80">
                    Beta fechado, por convite. Feito para quem atende sozinho(a): dentistas de harmonização orofacial,
                    biomédicos(as) e enfermeiros(as) estetas.
                </p>
            </div>

            <FaceComparison />
        </section>
    );
}

/** Stays out of the way while the hero or the form already has the same button on screen. */
function StickyCta() {
    const [visible, setVisible] = useState(false);

    useEffect(() => {
        const onScreen = new Set<Element>();
        const observer = new IntersectionObserver((entries) => {
            for (const entry of entries) {
                if (entry.isIntersecting) {
                    onScreen.add(entry.target);
                } else {
                    onScreen.delete(entry.target);
                }
            }
            setVisible(onScreen.size === 0);
        });

        document.querySelectorAll('#inicio, #lista-de-espera').forEach((section) => observer.observe(section));

        return () => observer.disconnect();
    }, []);

    if (!visible) {
        return null;
    }

    return (
        <div
            id="cta-fixo"
            className="fixed inset-x-0 bottom-0 z-40 border-t border-ink/10 bg-white px-4 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] lg:hidden"
        >
            <a
                href="#lista-de-espera"
                className="flex min-h-12 w-full items-center justify-center rounded-md bg-wine px-6 font-semibold text-white"
            >
                Entrar na lista de espera
            </a>
        </div>
    );
}

const mechanisms = [
    {
        title: 'Assinatura eletrônica avançada',
        body: 'Seguimos o padrão descrito no art. 4º, II, da Lei 14.063/2020: vínculo unívoco com o signatário, controle exclusivo e detecção de qualquer alteração posterior.',
    },
    {
        title: 'Verificação pública',
        body: 'Cada documento assinado ganha um código que qualquer pessoa confere em /verificar, sem acesso a dados de saúde, junto ao nome do profissional responsável e ao seu registro no conselho.',
    },
    {
        title: 'Na cadeira ou por link',
        body: 'O paciente assina no seu aparelho durante a consulta ou recebe o link de assinatura e assina no próprio celular.',
    },
];

function Signature() {
    return (
        <section
            id="mecanismos"
            aria-labelledby="mecanismos-titulo"
            className="mx-auto grid max-w-7xl gap-12 px-5 py-20 sm:px-8 sm:py-28 lg:grid-cols-[1.1fr_1fr] lg:items-center lg:gap-20"
        >
            <SignedDocument className="order-last lg:order-first" />

            <div>
                <h2 id="mecanismos-titulo" className={sectionTitle}>
                    Um termo assinado que qualquer pessoa pode conferir
                </h2>

                <dl className="mt-10 space-y-7">
                    {mechanisms.map((mechanism) => (
                        <div key={mechanism.title}>
                            <dt className="text-lg font-semibold text-ink">{mechanism.title}</dt>
                            <dd className="mt-1 max-w-prose leading-relaxed text-ink-muted">{mechanism.body}</dd>
                        </div>
                    ))}
                </dl>
            </div>
        </section>
    );
}

const features: { title: string; body: string; screenTitle?: string; label: string; screen: ReactNode }[] = [
    {
        title: 'Prontuário e pacientes',
        body: 'Cadastro com CPF validado, endereço, anamnese e autorização de uso de imagem, tudo em uma linha do tempo por paciente.',
        label: 'Ilustração da tela de prontuário do paciente',
        screen: <Prontuario />,
    },
    {
        title: 'Procedimentos e fotos',
        body: 'Fotos de antes, marcação, depois e retorno de 15 dias, comparáveis lado a lado. Ajuda a registrar a autorização de uso de imagem que o CFO exige (Res. 196/2019).',
        screenTitle: 'Procedimento',
        label: 'Ilustração da tela de documentação fotográfica de procedimentos',
        screen: <ProcedimentosFotos />,
    },
    {
        title: 'Agenda integrada ao Google Agenda',
        body: 'Consultas sincronizadas nos dois sentidos, em um calendário próprio do VisoCare. Do paciente, o Google recebe só o nome e o procedimento, com data, horário e duração.',
        screenTitle: 'Agenda',
        label: 'Ilustração da tela de agenda sincronizada com o Google Agenda',
        screen: <Agenda />,
    },
    {
        title: 'Orçamentos com link público',
        body: 'Monte o orçamento, envie um link público e acompanhe a situação: rascunho, enviado, aprovado ou rejeitado.',
        label: 'Ilustração da tela de orçamentos visuais',
        screen: <Orcamentos />,
    },
    {
        title: 'Retornos e o dia de hoje',
        body: 'Veja quem está em atraso, quem retorna esta semana e o que vence nos próximos 30 dias, a partir da data de cada procedimento.',
        screenTitle: 'Hoje',
        label: 'Ilustração da tela de retornos e do dia de hoje',
        screen: <Retornos />,
    },
    {
        title: 'Central de documentos',
        body: 'Anamnese, autorização de uso de imagem, contratos e termos de procedimento, cada um com sua versão e sua situação de assinatura.',
        label: 'Ilustração da tela de central de documentos',
        screen: <Documentos />,
    },
    {
        title: 'Segurança e privacidade',
        body: 'Autenticação em dois fatores, documentos assinados em armazenamento privado e links de download com prazo.',
        label: 'Ilustração da tela de segurança e privacidade',
        screen: <Seguranca />,
    },
];

/** One list, two readings: a swipeable strip of screens on a phone, an index beside a single screen on a desktop. */
function Features() {
    const [selected, setSelected] = useState(0);
    const active = features[selected];

    return (
        <section id="recursos" aria-labelledby="recursos-titulo" className="border-t border-ink/10 py-20 sm:py-28">
            <div className="mx-auto max-w-7xl px-5 sm:px-8">
                <h2 id="recursos-titulo" className={`max-w-3xl ${sectionTitle}`}>
                    O que o VisoCare já faz
                </h2>
                <p className="mt-4 max-w-xl text-lg leading-relaxed text-ink-muted">
                    Tudo abaixo já está no beta. As telas são ilustrações do produto, sem dados de paciente.
                </p>
            </div>

            <div className="mx-auto mt-12 max-w-7xl lg:grid lg:grid-cols-[1fr_1.1fr] lg:gap-16 lg:px-8">
                <ul className="flex snap-x snap-mandatory scroll-px-5 gap-4 overflow-x-auto px-5 pb-4 sm:scroll-px-8 sm:px-8 lg:block lg:overflow-visible lg:p-0">
                    {features.map((feature, index) => (
                        <li
                            key={feature.title}
                            onPointerEnter={() => setSelected(index)}
                            className="flex w-[84%] max-w-sm shrink-0 snap-start flex-col lg:w-auto lg:max-w-none lg:border-b lg:border-ink/10 lg:py-5 lg:first:pt-0 lg:last:border-0"
                        >
                            <h3 className="text-xl font-semibold tracking-tight">
                                <button
                                    type="button"
                                    aria-pressed={index === selected}
                                    onClick={() => setSelected(index)}
                                    onFocus={() => setSelected(index)}
                                    className={`text-left transition-colors ${index === selected ? 'text-ink lg:text-rose-deep' : 'text-ink'}`}
                                >
                                    {feature.title}
                                </button>
                            </h3>
                            <p className="mt-1.5 leading-relaxed text-ink-muted">{feature.body}</p>

                            <Screen
                                title={feature.screenTitle}
                                label={feature.label}
                                className="mt-6 border border-ink/10 lg:hidden"
                            >
                                {feature.screen}
                            </Screen>
                        </li>
                    ))}
                </ul>

                <div className="hidden lg:block">
                    <div className="sticky top-8 grid min-h-[42rem] place-items-center rounded-lg bg-blush p-10">
                        <Screen title={active.screenTitle} label={active.label} className="max-w-[21rem] [zoom:1.2]">
                            {active.screen}
                        </Screen>
                    </div>
                </div>
            </div>

            <div id="em-breve" className="mx-auto mt-12 max-w-7xl px-5 sm:px-8">
                <p className="max-w-3xl leading-relaxed text-ink-muted">
                    <strong className="font-semibold text-ink">Em desenvolvimento: lembretes de retorno.</strong> Aviso
                    quando o intervalo do procedimento estiver terminando. Ainda não disponível no beta e sem data
                    anunciada; quem estiver na lista testa primeiro.
                </p>
            </div>
        </section>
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
        <section id="como-funciona" aria-labelledby="como-funciona-titulo" className="bg-blush py-20 sm:py-28">
            <div className="mx-auto max-w-7xl px-5 sm:px-8">
                <h2 id="como-funciona-titulo" className={`max-w-4xl ${sectionTitle}`}>
                    Sem secretária e sem computador na sala
                </h2>
                <p className="mt-4 max-w-xl text-lg leading-relaxed text-ink/85">
                    Os três passos acontecem no seu celular, com o paciente na cadeira.
                </p>

                <ol className="mt-14 grid gap-10 lg:grid-cols-3 lg:gap-12">
                    {steps.map((step, index) => (
                        <li key={step.title} className="border-t-2 border-ink pt-5">
                            <h3 className="text-xl leading-snug font-semibold tracking-tight text-ink">
                                {index + 1}. {step.title}
                            </h3>
                            <p className="mt-3 leading-relaxed text-ink/85">{step.body}</p>
                        </li>
                    ))}
                </ol>
            </div>
        </section>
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
        <section
            id="o-que-fica-registrado"
            aria-labelledby="o-que-fica-registrado-titulo"
            className="bg-wine py-20 text-white sm:py-28"
        >
            <div className="mx-auto max-w-7xl px-5 sm:px-8">
                <h2 id="o-que-fica-registrado-titulo" className={`max-w-3xl ${sectionTitle}`}>
                    O que fica registrado em cada assinatura
                </h2>
                <p className="mt-4 max-w-xl text-lg leading-relaxed text-white/80">
                    É o que o sistema grava no instante em que alguém assina.
                </p>

                <dl className="mt-14 border-b border-white/20">
                    {evidence.map((item) => (
                        <div
                            key={item.term}
                            className="grid gap-1 border-t border-white/20 py-4 sm:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] sm:gap-8"
                        >
                            <dt className="font-semibold text-blush">{item.term}</dt>
                            <dd className="leading-relaxed text-white/85">{item.description}</dd>
                        </div>
                    ))}
                </dl>

                <p className="mt-10 max-w-3xl text-sm leading-relaxed text-white/75">
                    Assinatura eletrônica avançada: seguimos o padrão descrito no art. 4º, II, da Lei 14.063/2020 —
                    vínculo unívoco com o signatário, controle exclusivo e detecção de qualquer alteração posterior.
                    Essa lei trata das interações com o poder público; entre profissional e paciente, o que vale é o
                    aceite expresso do meio eletrônico pelas duas partes (MP 2.200-2/2001, art. 10, § 2º). Não usamos
                    token nem certificado emitido por autoridade certificadora. Construída para ser defendida se
                    questionada: você mostra o que foi registrado.
                </p>
            </div>
        </section>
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
        <section
            id="perguntas"
            aria-labelledby="perguntas-titulo"
            className="mx-auto grid max-w-7xl gap-10 px-5 py-20 sm:px-8 sm:py-28 lg:grid-cols-[1fr_2fr] lg:gap-16"
        >
            <h2 id="perguntas-titulo" className={`self-start lg:sticky lg:top-8 ${sectionTitle}`}>
                Perguntas frequentes
            </h2>

            <div className="divide-y divide-ink/15 border-y border-ink/15">
                {questions.map((item, index) => (
                    <details key={item.question} className="group" open={index === 0}>
                        <summary className="flex min-h-14 cursor-pointer list-none items-center justify-between gap-6 py-4 text-left text-lg leading-snug font-medium text-ink marker:content-[''] hover:text-rose-deep [&::-webkit-details-marker]:hidden">
                            <span>{item.question}</span>
                            <svg
                                aria-hidden="true"
                                className="size-5 shrink-0 transition-transform duration-200 group-open:rotate-45 motion-reduce:transition-none"
                                viewBox="0 0 20 20"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.5"
                            >
                                <path d="M10 3v14M3 10h14" />
                            </svg>
                        </summary>
                        <p className="max-w-prose pb-6 leading-relaxed text-ink-muted">{item.answer}</p>
                    </details>
                ))}
            </div>
        </section>
    );
}

function Waitlist({ professions, formToken }: Props) {
    return (
        <section id="lista-de-espera" aria-labelledby="lista-de-espera-titulo" className="bg-blush py-20 sm:py-28">
            <div className="mx-auto grid max-w-7xl gap-12 px-5 sm:px-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,32rem)] lg:gap-20">
                <div id="beta">
                    <h2 id="lista-de-espera-titulo" className={sectionTitle}>
                        Entre na lista do beta, fechado e gratuito
                    </h2>

                    <div className="mt-6 max-w-lg space-y-4 text-lg leading-relaxed text-ink/85">
                        <p>
                            Os convites saem em lotes pequenos, na ordem da lista. Avisamos pelo WhatsApp quando abrir a
                            sua vaga; se não der certo, por e-mail.
                        </p>
                        <p>
                            Não há cartão nem cobrança durante o beta. O preço será definido junto com quem usar o beta.
                        </p>
                    </div>
                </div>

                <div className="rounded-lg bg-white p-6 sm:p-9">
                    <WaitlistForm professions={professions} formToken={formToken} />
                </div>
            </div>
        </section>
    );
}
