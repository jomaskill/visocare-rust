import { TodayAgenda, type AgendaDay } from '@/components/scheduling/today-agenda';
import { TomorrowList, type NextAgendaDay } from '@/components/scheduling/tomorrow-list';
import AppLayout from '@/layouts/app';

interface Props {
    agenda: AgendaDay;
    nextDay: NextAgendaDay | null;
}

export default function Dashboard({ agenda, nextDay }: Props) {
    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-5 pb-6">
                <TodayAgenda agenda={agenda} />

                {nextDay !== null && <TomorrowList nextDay={nextDay} />}
            </div>
        </AppLayout>
    );
}
