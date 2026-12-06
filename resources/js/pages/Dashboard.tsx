import { PendingPanel, type PendingCounts } from '@/components/dashboard/pending-panel';
import { TodayAgenda, type AgendaDay } from '@/components/scheduling/today-agenda';
import { TomorrowList, type NextAgendaDay } from '@/components/scheduling/tomorrow-list';
import AppLayout from '@/layouts/app';

interface Props {
    agenda: AgendaDay;
    nextDay: NextAgendaDay | null;
    pending: PendingCounts;
}

export default function Dashboard({ agenda, nextDay, pending }: Props) {
    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-5 pb-6" data-tour-page="dashboard">
                <TodayAgenda agenda={agenda} />

                {nextDay !== null && <TomorrowList nextDay={nextDay} />}

                <PendingPanel pending={pending} />
            </div>
        </AppLayout>
    );
}
