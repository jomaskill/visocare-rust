import { useState } from 'react';

import type { AcceptedQuote } from '@/components/dashboard/accepted-quote-list';
import type { EvaluationRequest } from '@/components/dashboard/evaluation-request-list';
import { OpportunitiesPanel, type Opportunities } from '@/components/dashboard/opportunities-panel';
import { PendingPanel, type PendingCounts } from '@/components/dashboard/pending-panel';
import type { ReturnRequest } from '@/components/dashboard/return-request-list';
import {
    AppointmentForm,
    type AppointmentFormTarget,
    openAppointmentForEditing,
} from '@/components/scheduling/appointment-form';
import type { GoogleCalendarBannerState } from '@/components/scheduling/google-calendar-banner';
import { LinkGoogleSlotForm, type UnlinkedSlot } from '@/components/scheduling/link-google-slot-form';
import { TodayAgenda, type AgendaDay } from '@/components/scheduling/today-agenda';
import { TomorrowList, type NextAgendaDay } from '@/components/scheduling/tomorrow-list';
import AppLayout from '@/layouts/app';

interface Props {
    agenda: AgendaDay;
    nextDay: NextAgendaDay | null;
    /** The professional's date in Brasília. */
    today: string;
    pending: PendingCounts;
    returnRequests: ReturnRequest[];
    acceptedQuotes: AcceptedQuote[];
    evaluationRequests: EvaluationRequest[];
    opportunities: Opportunities;
    googleCalendar: GoogleCalendarBannerState;
}

export default function Dashboard({
    agenda,
    nextDay,
    today,
    pending,
    returnRequests,
    acceptedQuotes,
    evaluationRequests,
    opportunities,
    googleCalendar,
}: Props) {
    const [booking, setBooking] = useState<AppointmentFormTarget | null>(null);
    const [linking, setLinking] = useState<UnlinkedSlot | null>(null);
    const editAppointment = (appointmentId: number) => void openAppointmentForEditing(appointmentId, setBooking);

    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-5 pb-6" data-tour-page="dashboard">
                <TodayAgenda
                    agenda={agenda}
                    googleCalendar={googleCalendar}
                    onEdit={editAppointment}
                    onLinkSlot={setLinking}
                />

                <PendingPanel
                    pending={pending}
                    returnRequests={returnRequests}
                    acceptedQuotes={acceptedQuotes}
                    evaluationRequests={evaluationRequests}
                    onBook={setBooking}
                />

                <OpportunitiesPanel opportunities={opportunities} onBook={setBooking} />

                {nextDay !== null && <TomorrowList nextDay={nextDay} onEdit={editAppointment} />}
            </div>

            <AppointmentForm target={booking} today={today} onClose={() => setBooking(null)} />
            <LinkGoogleSlotForm slot={linking} onClose={() => setLinking(null)} />
        </AppLayout>
    );
}
