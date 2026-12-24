import { LockKeyhole } from 'lucide-react';

import { StatusCard } from '@/components/public-signing/status-card';
import PublicPageLayout from '@/layouts/public-page';

interface Props {
    professional: { name: string; registration: string | null };
}

/** The patient's private page. Until they prove who they are it names only the professional. */
export default function Show({ professional }: Props) {
    return (
        <PublicPageLayout>
            <div className="mx-auto max-w-lg">
                <StatusCard icon={LockKeyhole} tone="zinc" title="Meu Resultado">
                    <p className="text-sm leading-relaxed text-zinc-500">
                        Esta página é particular e está sendo preparada por {professional.name}
                        {professional.registration && ` (${professional.registration})`}.
                    </p>
                </StatusCard>
            </div>
        </PublicPageLayout>
    );
}
