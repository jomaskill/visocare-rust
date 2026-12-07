import { router } from '@inertiajs/react';
import { driver } from 'driver.js';
import type { DriveStep, Driver, Popover } from 'driver.js';

import { isVisibleAnchor, resolveContinuation } from './app-tour-model';

/*
 * The guided tour walks the main menu one page at a time. Each page marks
 * itself with `data-tour-page` and its highlights with `data-tour`; when a
 * page's steps run out the tour visits the next page and picks up there.
 * State lives at module level so it survives Inertia visits.
 */

type TourPage = 'dashboard' | 'agenda' | 'patients' | 'documents' | 'gallery' | 'budgets' | 'settings';

let hasAutoStarted = false;
let activeTour: Driver | null = null;
let pendingTourPage: TourPage | null = null;

const target = (name: string): Element | undefined => {
    const elements = Array.from(document.querySelectorAll(`[data-tour="${name}"]`));

    return elements.find((element) => {
        const rect = element.getBoundingClientRect();
        const style = window.getComputedStyle(element);

        return isVisibleAnchor({
            width: rect.width,
            height: rect.height,
            display: style.display,
            visibility: style.visibility,
        });
    });
};

const step = (name: string, popover: Popover): DriveStep | null => {
    const element = target(name);

    if (!element) {
        return null;
    }

    return { element, popover };
};

const panelStep = (name: string, tab: string, popover: Popover): DriveStep | null => {
    if (!document.querySelector(`[data-tour="${name}"]`)) {
        return null;
    }

    return {
        element: () => document.querySelector(`[data-tour="${name}"]`) as Element,
        popover,
        onHighlightStarted: (_element, _step, { driver: activeDriver }) => {
            document.querySelector<HTMLElement>(`[data-settings-tab="${tab}"]`)?.click();

            window.requestAnimationFrame(() => {
                if (activeDriver?.isActive()) {
                    activeDriver.refresh();
                }
            });
        },
    };
};

const isMobileShell = () => window.matchMedia('(max-width: 1023px)').matches;

const navPopover = (title: string, description: string): Popover => ({
    title,
    description,
    side: isMobileShell() ? 'top' : 'right',
    align: 'center',
});

const currentPage = (): TourPage =>
    (document.querySelector<HTMLElement>('[data-tour-page]')?.dataset.tourPage as TourPage | undefined) ?? 'dashboard';

const pageOrder: TourPage[] = ['dashboard', 'agenda', 'patients', 'documents', 'gallery', 'budgets', 'settings'];

const firstPage = pageOrder[0];

const pageUrls: Record<TourPage, string> = {
    dashboard: '/inicio',
    agenda: '/agenda',
    patients: '/patients',
    documents: '/documents',
    gallery: '/gallery',
    budgets: '/treatment-plans',
    settings: '/settings',
};

const nextPage = (): TourPage | null => {
    const index = pageOrder.indexOf(currentPage());

    if (index === -1 || index === pageOrder.length - 1) {
        return null;
    }

    return pageOrder[index + 1];
};

const navigateToTourPage = (page: TourPage) => {
    pendingTourPage = page;
    router.visit(pageUrls[page]);
};

const dashboardSteps = () => [
    step('dashboard-today-agenda', {
        title: 'Agenda de hoje',
        description: 'Acompanhe os atendimentos e retornos do dia e confirme a presença de cada paciente.',
        side: 'bottom',
        align: 'center',
    }),
    step('dashboard-metrics', {
        title: 'Pendências',
        description: 'Veja retornos em atraso, documentos não assinados e orçamentos em aberto em um só lugar.',
        side: 'bottom',
        align: 'center',
    }),
    step('dashboard-opportunities', {
        title: 'Oportunidades',
        description: 'Confira os retornos previstos para os próximos 30 dias e agende a volta direto daqui.',
        side: 'bottom',
        align: 'center',
    }),
    step(
        'nav-agenda',
        navPopover('Próxima área: Agenda', 'Ao avançar, o tour abre o calendário para continuar o passo a passo.'),
    ),
];

const agendaSteps = () => [
    step('agenda-toolbar', {
        title: 'Calendário',
        description:
            'Alterne entre semana e próximos 30 dias e navegue entre os períodos para encontrar a data que precisa.',
        side: 'bottom',
        align: 'center',
    }),
    step('agenda-create', {
        title: 'Novo agendamento',
        description: 'Marque um atendimento a partir daqui: escolha o paciente, o dia e o horário em poucos toques.',
        side: 'left',
        align: 'center',
    }),
    step('agenda-grid', {
        title: 'Remarcar arrastando',
        description: 'Arraste um agendamento no calendário para mudá-lo de horário ou de dia sem abrir o formulário.',
        side: 'top',
        align: 'center',
    }),
    step(
        'nav-patients',
        navPopover(
            'Próxima área: Pacientes',
            'Ao avançar, o tour abre a lista de pacientes para continuar o passo a passo.',
        ),
    ),
];

const patientSteps = () => [
    step('patients-header', {
        title: 'Pacientes',
        description:
            'Aqui fica a base dos prontuários: dados, histórico clínico, documentos, procedimentos e orçamentos.',
        side: 'bottom',
        align: 'start',
    }),
    step('patients-create', {
        title: 'Novo paciente',
        description: 'Cadastre o paciente antes de registrar procedimentos, fotos e documentos.',
        side: 'left',
        align: 'center',
    }),
    step('patients-search', {
        title: 'Busca clínica',
        description: 'Encontre pacientes por nome, telefone ou CPF sem sair da lista.',
        side: 'bottom',
        align: 'center',
    }),
    step('patients-filters', {
        title: 'Filtros de acompanhamento',
        description: 'Use filtros para localizar pendências, retornos, orçamentos e pacientes sem atividade recente.',
        side: 'bottom',
        align: 'start',
    }),
    step('patients-list', {
        title: 'Ações rápidas',
        description: 'Abra o prontuário ou vá direto para procedimento, documentos, orçamento e WhatsApp.',
        side: 'top',
        align: 'center',
    }),
];

const documentSteps = () => [
    step('documents-header', {
        title: 'Documentos',
        description: 'Acompanhe anamnese, autorização de imagem, termos de procedimento e prontuários.',
        side: 'bottom',
        align: 'start',
    }),
    step('documents-search', {
        title: 'Buscar paciente',
        description: 'Filtre rapidamente por nome ou CPF para encontrar documentos pendentes.',
        side: 'bottom',
        align: 'center',
    }),
    step('documents-filters', {
        title: 'Pendências',
        description: 'Alterne entre todos os pacientes e somente os que ainda precisam preencher ou assinar algo.',
        side: 'bottom',
        align: 'center',
    }),
    step('documents-list', {
        title: 'Status por paciente',
        description: 'Cada cartão mostra o que já está em dia e o que ainda precisa de assinatura.',
        side: 'top',
        align: 'center',
    }),
    step('documents-rows', {
        title: 'Compartilhar ou imprimir',
        description: 'Abra o documento, copie o link de assinatura, envie pelo WhatsApp ou imprima.',
        side: 'top',
        align: 'center',
    }),
];

const gallerySteps = () => [
    step('gallery-header', {
        title: 'Fotos',
        description: 'Use esta área para revisar a documentação fotográfica dos procedimentos.',
        side: 'bottom',
        align: 'start',
    }),
    step('gallery-summary', {
        title: 'Resumo visual',
        description: 'Veja quantos procedimentos estão pendentes, completos ou sem fotos.',
        side: 'bottom',
        align: 'center',
    }),
    step('gallery-search', {
        title: 'Busca de fotos',
        description: 'Localize registros por paciente ou pelo nome do procedimento.',
        side: 'bottom',
        align: 'center',
    }),
    step('gallery-filters', {
        title: 'Filtros de documentação',
        description: 'Separe rapidamente procedimentos completos dos que ainda precisam de fotos.',
        side: 'bottom',
        align: 'center',
    }),
    step('gallery-worklist', {
        title: 'Lista de procedimentos',
        description:
            'Complete fotos pendentes, abra a galeria e compare antes e depois quando houver registros suficientes.',
        side: 'top',
        align: 'center',
    }),
    step('gallery-slots', {
        title: 'Etiquetas fotográficas',
        description: 'Cada espaço mostra uma foto registrada ou leva direto para adicionar a imagem que falta.',
        side: 'top',
        align: 'center',
    }),
    step('gallery-actions', {
        title: 'Galeria e comparação',
        description: 'Use as ações para revisar fotos ou abrir a comparação de antes e depois.',
        side: 'top',
        align: 'center',
    }),
];

const budgetSteps = () => [
    step('budgets-header', {
        title: 'Orçamentos',
        description: 'Crie e acompanhe planos de tratamento visuais para seus pacientes.',
        side: 'bottom',
        align: 'start',
    }),
    step('budgets-create', {
        title: 'Novo orçamento',
        description: 'Escolha um paciente e monte uma proposta visual com itens do catálogo.',
        side: 'left',
        align: 'center',
    }),
    step('budgets-search', {
        title: 'Buscar propostas',
        description: 'Encontre orçamentos por paciente ou título do plano.',
        side: 'bottom',
        align: 'center',
    }),
    step('budgets-filters', {
        title: 'Status do orçamento',
        description: 'Filtre por rascunho, enviado, aprovado, rejeitado ou arquivado.',
        side: 'bottom',
        align: 'center',
    }),
    step('budgets-list', {
        title: 'Acompanhamento comercial',
        description: 'Veja valores, status e datas para acompanhar cada proposta enviada.',
        side: 'top',
        align: 'center',
    }),
    step('budgets-row-actions', {
        title: 'Ações do orçamento',
        description: 'Edite, duplique, copie link, gere mensagem para WhatsApp e atualize o status.',
        side: 'left',
        align: 'center',
    }),
    step(
        'profile-settings',
        navPopover(
            'Próxima área: Configurações',
            'Ao avançar, o tour abre as configurações da sua conta para o último passo.',
        ),
    ),
];

const settingsSteps = () => [
    step('settings-tabs', {
        title: 'Seções das configurações',
        description: 'Navegue entre Perfil, Segurança, Integrações e Plano para ajustar cada parte da sua conta.',
        side: 'bottom',
        align: 'start',
    }),
    panelStep('settings-panel-profile', 'profile', {
        title: 'Perfil',
        description:
            'Atualize seus dados profissionais — nome, título, conselho profissional e registro —, aceite o termo de assinatura eletrônica e desenhe a sua assinatura.',
        side: 'top',
        align: 'center',
    }),
    panelStep('settings-panel-security', 'security', {
        title: 'Segurança',
        description:
            'Troque a sua senha quando precisar e ative a verificação em duas etapas para proteger a sua conta.',
        side: 'top',
        align: 'center',
    }),
    panelStep('settings-panel-integrations', 'integrations', {
        title: 'Integrações',
        description: 'Conecte a sua conta Google e sincronize os atendimentos com o Google Agenda.',
        side: 'top',
        align: 'center',
    }),
    panelStep('settings-panel-subscription', 'subscription', {
        title: 'Plano',
        description: 'Acompanhe a sua assinatura e veja os detalhes do seu plano a qualquer momento.',
        side: 'top',
        align: 'center',
    }),
];

const pageSteps = (): (DriveStep | null)[] => {
    switch (currentPage()) {
        case 'agenda':
            return agendaSteps();
        case 'patients':
            return patientSteps();
        case 'documents':
            return documentSteps();
        case 'gallery':
            return gallerySteps();
        case 'budgets':
            return budgetSteps();
        case 'settings':
            return settingsSteps();
        default:
            return dashboardSteps();
    }
};

const steps = () => pageSteps().filter((tourStep): tourStep is DriveStep => tourStep !== null);

/** Finishing and closing early both count: either way the tour stops starting on its own. */
const markTourCompleted = () => {
    router.post('/app-tour/completion', {}, { preserveScroll: true, preserveState: true });
};

const startTour = () => {
    const tourSteps = steps();
    const followingPage = nextPage();
    const continuation = resolveContinuation(tourSteps.length, followingPage);

    if (continuation === 'navigate' && followingPage) {
        navigateToTourPage(followingPage);

        return;
    }

    if (continuation === 'complete') {
        markTourCompleted();

        return;
    }

    if (activeTour?.isActive()) {
        activeTour.destroy();
    }

    let completionDispatched = false;
    let navigatingToNextPage = false;

    activeTour = driver({
        steps: tourSteps,
        animate: !window.matchMedia('(prefers-reduced-motion: reduce)').matches,
        allowClose: true,
        allowKeyboardControl: true,
        disableActiveInteraction: true,
        overlayColor: '#2C2C2C',
        overlayOpacity: 0.46,
        popoverClass: 'viso-tour-popover',
        stagePadding: 8,
        stageRadius: 16,
        showButtons: ['next', 'previous', 'close'],
        showProgress: true,
        progressText: '{{current}} de {{total}}',
        nextBtnText: 'Próximo',
        prevBtnText: 'Voltar',
        doneBtnText: followingPage ? 'Próxima área' : 'Concluir',
        onNextClick: (_element, _step, { driver: activeDriver }) => {
            if (activeDriver.hasNextStep()) {
                activeDriver.moveNext();

                return;
            }

            const page = nextPage();

            if (page) {
                navigatingToNextPage = true;
                activeDriver.destroy();
                navigateToTourPage(page);

                return;
            }

            if (!completionDispatched) {
                completionDispatched = true;
                markTourCompleted();
            }

            activeDriver.destroy();
        },
        onDestroyed: () => {
            if (navigatingToNextPage || completionDispatched) {
                return;
            }

            completionDispatched = true;
            markTourCompleted();
        },
    });

    activeTour.drive();
};

/** The tour always opens on the dashboard, wherever it was started from. */
export const startGlobalTour = () => {
    if (currentPage() === firstPage && document.querySelector('[data-tour-page]')) {
        startTour();

        return;
    }

    navigateToTourPage(firstPage);
};

const maybeAutoStart = (autoStart: boolean) => {
    if (hasAutoStarted || !autoStart) {
        return;
    }

    hasAutoStarted = true;
    window.setTimeout(startGlobalTour, 450);
};

const maybeContinueTour = () => {
    if (!pendingTourPage || currentPage() !== pendingTourPage) {
        return;
    }

    pendingTourPage = null;
    window.setTimeout(startTour, 450);
};

/** Run after every page the shell renders, as Livewire's `navigated` hook did. */
export const initializeTour = (autoStart: boolean) => {
    maybeContinueTour();
    maybeAutoStart(autoStart);
};
