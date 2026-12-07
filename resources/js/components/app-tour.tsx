import { usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import 'driver.js/dist/driver.css';
import './app-tour.css';
import { initializeTour } from '@/lib/app-tour';

export { startGlobalTour } from '@/lib/app-tour';

/** Picks the tour up after each visit, and starts it once for anyone who has not finished it. */
export function AppTour() {
    const page = usePage<{ appTourAutoStart: boolean }>();
    const autoStart = page.props.appTourAutoStart;

    useEffect(() => {
        initializeTour(autoStart);
    }, [page.url, page.component, autoStart]);

    return null;
}
