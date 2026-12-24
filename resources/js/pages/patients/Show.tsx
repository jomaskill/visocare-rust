import { Link, router } from '@inertiajs/react';
import {
    Archive,
    ArrowLeftRight,
    ArrowRight,
    CalendarDays,
    Camera,
    ClipboardList,
    EllipsisVertical,
    FileText,
    Images,
    Pencil,
    Plus,
    QrCode,
    Trash2,
    TriangleAlert,
} from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';

import { EmptyState, emptyStateActionClasses } from '@/components/empty-state';
import { CurrencyDollarIcon, WhatsAppIcon } from '@/components/icons';
import { ContactHistory, type ContactEntry } from '@/components/patients/contact-history';
import { FollowUpPanel, type FollowUp } from '@/components/patients/follow-up-panel';
import { PatientDialog, type PatientDetails } from '@/components/patients/patient-dialog';
import { PhotoUpload, type PhotoLabel } from '@/components/patients/photo-upload';
import { comparisonPair, PhotoComparison, PhotoGallery, type GalleryPhoto } from '@/components/patients/photo-viewer';
import { ProcedureProducts, type ProductEntry } from '@/components/patients/procedure-products';
import { ProcedureReturns, type ReturnEntry } from '@/components/patients/procedure-returns';
import { ResultPageDialog, type ResultPage } from '@/components/patients/result-page-dialog';
import { AppointmentCard, type AppointmentCardData } from '@/components/scheduling/appointment-card';
import {
    AppointmentForm,
    openAppointmentForEditing,
    type AppointmentFormTarget,
} from '@/components/scheduling/appointment-form';
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import AppLayout from '@/layouts/app';

type Category =
    | 'toxina_botulinica'
    | 'bio_stimulator'
    | 'lips_filling'
    | 'facial_filling'
    | 'skinbooster'
    | 'microagulhamento'
    | 'pdo_liso'
    | 'pdo_farpado'
    | 'peel'
    | 'laser'
    | 'melasma'
    | 'lipo_enzimatica'
    | 'other';

interface Procedure {
    id: number;
    title: string;
    category: Category;
    categoryLabel: string;
    price: string | null;
    date: string;
    description: string | null;
    photos: { label: PhotoLabel; name: string; count: number }[];
    gallery: GalleryPhoto[];
    returns: ReturnEntry[];
    products: ProductEntry[];
}

interface TreatmentPlan {
    id: number;
    title: string;
    total: string;
    createdAgo: string | null;
    status: 'draft' | 'sent' | 'approved' | 'rejected' | 'archived';
    statusLabel: string;
}

type MissingItemType = 'photo_antes' | 'photo_depois' | 'unsigned_agreement' | 'no_return' | 'anamnese' | 'image_auth';

interface MissingItem {
    type: MissingItemType;
    label: string;
}

interface Props {
    patient: {
        id: number;
        name: string;
        initial: string;
        phone: string | null;
        cpf: string | null;
        address: string | null;
        notes: string | null;
        whatsappUrl: string | null;
    };
    details: PatientDetails;
    procedures: Procedure[];
    upcomingAppointments: AppointmentCardData[];
    treatmentPlans: TreatmentPlan[];
    missingItems: MissingItem[];
    /** `dd/mm/aaaa`, or `null` when no signed document is held. */
    retentionEndsAt: string | null;
    contacts: ContactEntry[];
    followUp: FollowUp;
    recentProducts: ProductEntry[];
    resultPage: ResultPage;
    today: string;
}

const categoryTones: Record<Category, string> = {
    toxina_botulinica: 'bg-purple-100 text-purple-700',
    bio_stimulator: 'bg-green-100 text-green-700',
    lips_filling: 'bg-rose-100 text-rose-700',
    facial_filling: 'bg-pink-100 text-pink-700',
    skinbooster: 'bg-blue-100 text-blue-700',
    microagulhamento: 'bg-teal-100 text-teal-700',
    pdo_liso: 'bg-indigo-100 text-indigo-700',
    pdo_farpado: 'bg-violet-100 text-violet-700',
    peel: 'bg-amber-100 text-amber-700',
    laser: 'bg-orange-100 text-orange-700',
    melasma: 'bg-fuchsia-100 text-fuchsia-700',
    lipo_enzimatica: 'bg-cyan-100 text-cyan-700',
    other: 'bg-gray-100 text-gray-700',
};

const photoTones: Record<PhotoLabel, string> = {
    antes: 'bg-slate-100 text-slate-700',
    depois: 'bg-emerald-100 text-emerald-700',
    marcacao: 'bg-violet-100 text-violet-700',
    retorno_15d: 'bg-sky-100 text-sky-700',
};

/** How many upcoming appointments show before "Ver tudo". */
const UPCOMING_SHOWN = 5;

/** The Livewire `patients.show` record: identity header and clinical timeline. */
export default function Show({
    patient,
    details,
    procedures,
    upcomingAppointments,
    treatmentPlans,
    missingItems,
    retentionEndsAt,
    contacts,
    followUp,
    recentProducts,
    resultPage,
    today,
}: Props) {
    const [editing, setEditing] = useState(false);
    const [sharingResult, setSharingResult] = useState(false);
    const [booking, setBooking] = useState<AppointmentFormTarget | null>(null);
    const [uploadingTo, setUploadingTo] = useState<number | null>(null);
    const [deleting, setDeleting] = useState<Procedure | null>(null);
    const [removing, setRemoving] = useState(false);
    const [viewing, setViewing] = useState<{
        photos: GalleryPhoto[];
        comparing: boolean;
    } | null>(null);
    const [showAllAppointments, setShowAllAppointments] = useState(false);
    const comparing = viewing?.comparing ? comparisonPair(viewing.photos) : null;

    const editAppointment = (appointmentId: number) => void openAppointmentForEditing(appointmentId, setBooking);
    const shownAppointments = showAllAppointments
        ? upcomingAppointments
        : upcomingAppointments.slice(0, UPCOMING_SHOWN);

    function uploadToLatest() {
        const latest = procedures[0];

        if (!latest) {
            toast.warning('Nenhum procedimento encontrado. Crie um primeiro.');

            return;
        }

        setUploadingTo(latest.id);
        document.querySelector(`[data-procedure="${latest.id}"]`)?.scrollIntoView({ behavior: 'smooth' });
    }

    function removeProcedure() {
        if (!deleting) {
            return;
        }

        router.delete(`/patients/${patient.id}/procedures/${deleting.id}`, {
            preserveScroll: true,
            onStart: () => setRemoving(true),
            onFinish: () => {
                setRemoving(false);
                setDeleting(null);
            },
        });
    }

    function archive() {
        if (window.confirm(`Arquivar ${patient.name}? Os documentos assinados continuam guardados.`)) {
            router.post(`/patients/${patient.id}/archive`);
        }
    }

    return (
        <AppLayout current="pacientes">
            <div className="mx-auto max-w-4xl space-y-6 pb-6">
                <div className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm">
                    <div className="flex items-start gap-4 p-5">
                        <div className="flex size-14 shrink-0 items-center justify-center rounded-full border-2 border-muted-beige bg-[#FAF5F5]">
                            <span className="font-serif text-xl font-semibold text-[#C18080]">{patient.initial}</span>
                        </div>
                        <div className="min-w-0 flex-1">
                            <h1 className="font-serif text-xl font-semibold text-charcoal">{patient.name}</h1>
                            {patient.phone && (
                                <a
                                    href={`tel:${patient.phone}`}
                                    className="text-sm text-zinc-400 transition-colors hover:text-[#C18080]"
                                >
                                    {patient.phone}
                                </a>
                            )}
                            {patient.cpf && <p className="mt-0.5 text-xs text-zinc-400">CPF: {patient.cpf}</p>}
                            {patient.address && <p className="mt-0.5 text-xs text-zinc-400">{patient.address}</p>}
                            {patient.notes && (
                                <p className="mt-2 text-sm leading-relaxed whitespace-pre-line text-zinc-500">
                                    {patient.notes}
                                </p>
                            )}
                        </div>
                    </div>

                    <div className="flex snap-x snap-mandatory overflow-x-auto border-t border-zinc-100">
                        {patient.whatsappUrl && (
                            <a
                                href={patient.whatsappUrl}
                                target="_blank"
                                rel="noopener"
                                className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-emerald-600 transition-colors hover:bg-emerald-50 active:bg-emerald-50"
                            >
                                <WhatsAppIcon className="size-5" />
                                <span className="text-center text-[9px] leading-tight font-medium">WhatsApp</span>
                            </a>
                        )}
                        <button
                            type="button"
                            onClick={() => setBooking({ patient: { id: patient.id, name: patient.name } })}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-[#C18080] transition-colors hover:bg-[#FAF5F5] active:bg-[#FAF5F5]"
                        >
                            <CalendarDays aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Agendar</span>
                        </button>
                        <Link
                            href={`/patients/${patient.id}/procedures/create`}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-[#C18080] transition-colors hover:bg-[#FAF5F5] active:bg-[#FAF5F5]"
                        >
                            <Plus aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Proc.</span>
                        </Link>
                        <button
                            type="button"
                            onClick={uploadToLatest}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-zinc-500 transition-colors hover:bg-zinc-50 active:bg-zinc-50"
                        >
                            <Camera aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Fotos</span>
                        </button>
                        <button
                            type="button"
                            onClick={() => setSharingResult(true)}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-[#C18080] transition-colors hover:bg-[#FAF5F5] active:bg-[#FAF5F5]"
                        >
                            <QrCode aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Meu Resultado</span>
                        </button>
                        <Link
                            href={`/patients/${patient.id}/agreements`}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-zinc-500 transition-colors hover:bg-zinc-50 active:bg-zinc-50"
                        >
                            <FileText aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Docs</span>
                        </Link>
                        <button
                            type="button"
                            onClick={() => setEditing(true)}
                            className="flex w-16 shrink-0 snap-start flex-col items-center gap-1 px-1 py-3 text-zinc-400 transition-colors hover:bg-zinc-50 active:bg-zinc-50"
                        >
                            <Pencil aria-hidden="true" className="size-5" />
                            <span className="text-center text-[9px] leading-tight font-medium">Editar</span>
                        </button>
                    </div>
                </div>

                <PatientDialog open={editing} onOpenChange={setEditing} patient={{ id: patient.id, details }} />

                <ResultPageDialog
                    open={sharingResult}
                    onOpenChange={setSharingResult}
                    patientId={patient.id}
                    resultPage={resultPage}
                    onEditPatient={() => {
                        setSharingResult(false);
                        setEditing(true);
                    }}
                />

                <AppointmentForm target={booking} today={today} onClose={() => setBooking(null)} />

                <ContactHistory patientId={patient.id} contacts={contacts} />

                <FollowUpPanel patientId={patient.id} followUp={followUp} />

                {upcomingAppointments.length > 0 && (
                    <div className="space-y-2">
                        <p className="px-1 text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                            Próximos agendamentos
                        </p>
                        {shownAppointments.map((appointment) => (
                            <AppointmentCard
                                key={appointment.id}
                                appointment={appointment}
                                context="patient"
                                onEdit={editAppointment}
                            />
                        ))}
                        {upcomingAppointments.length > UPCOMING_SHOWN && !showAllAppointments && (
                            <button
                                type="button"
                                onClick={() => setShowAllAppointments(true)}
                                className="text-xs font-medium text-[#C18080]"
                            >
                                Ver tudo
                            </button>
                        )}
                    </div>
                )}

                {treatmentPlans.length > 0 && (
                    <div className="space-y-2">
                        <p className="px-1 text-xs font-semibold tracking-wider text-zinc-400 uppercase">
                            Orçamentos Visuais
                        </p>
                        {treatmentPlans.map((plan) => (
                            <Link
                                key={plan.id}
                                href={`/treatment-plans/${plan.id}/edit`}
                                className="flex items-center gap-3 rounded-2xl border border-zinc-100 bg-white px-4 py-3 shadow-sm transition-colors hover:border-muted-beige"
                            >
                                <div className="flex size-9 shrink-0 items-center justify-center rounded-full border border-muted-beige bg-[#FAF5F5]">
                                    <CurrencyDollarIcon className="size-4 text-[#C18080]" />
                                </div>
                                <div className="min-w-0 flex-1">
                                    <p className="truncate text-sm font-medium text-zinc-800">{plan.title}</p>
                                    <p className="text-xs text-zinc-400">
                                        {plan.total}
                                        {plan.createdAgo && ` · ${plan.createdAgo}`}
                                    </p>
                                </div>
                                <span
                                    className={`shrink-0 rounded-full px-2 py-0.5 text-xs ${['sent', 'approved'].includes(plan.status) ? 'bg-emerald-100 text-emerald-700' : 'bg-zinc-100 text-zinc-500'}`}
                                >
                                    {plan.statusLabel}
                                </span>
                            </Link>
                        ))}
                    </div>
                )}

                {missingItems.length > 0 && (
                    <div className="space-y-2 rounded-2xl border border-amber-100 bg-amber-50 p-4">
                        <div className="flex items-center gap-2">
                            <TriangleAlert aria-hidden="true" className="size-4 shrink-0 text-amber-500" />
                            <p className="text-xs font-semibold tracking-wider text-amber-700 uppercase">
                                Itens pendentes
                            </p>
                        </div>
                        <ul className="space-y-1.5">
                            {missingItems.map((item) => (
                                <li key={item.type} className="flex items-center gap-2">
                                    <MissingItemLink
                                        item={item}
                                        patientId={patient.id}
                                        latestProcedureId={procedures[0]?.id ?? null}
                                        onUpload={uploadToLatest}
                                    />
                                </li>
                            ))}
                        </ul>
                    </div>
                )}

                {procedures.length === 0 ? (
                    <EmptyState
                        icon={ClipboardList}
                        eyebrow="Linha do tempo clínica"
                        title="Registre o primeiro procedimento"
                        description="Comece o histórico clínico deste paciente com os detalhes do atendimento, valores e documentação fotográfica."
                    >
                        <Link href={`/patients/${patient.id}/procedures/create`} className={emptyStateActionClasses}>
                            <Plus aria-hidden="true" className="size-4" />
                            Novo procedimento
                        </Link>
                    </EmptyState>
                ) : (
                    <div className="space-y-5">
                        {procedures.map((procedure) => (
                            <TimelineEntry
                                key={procedure.id}
                                patientId={patient.id}
                                procedure={procedure}
                                recentProducts={recentProducts}
                                today={today}
                                uploading={uploadingTo === procedure.id}
                                onUpload={(open) => setUploadingTo(open ? procedure.id : null)}
                                onDelete={() => setDeleting(procedure)}
                                onView={(comparing) => setViewing({ photos: procedure.gallery, comparing })}
                            />
                        ))}
                    </div>
                )}

                {comparing ? (
                    <PhotoComparison
                        before={comparing[0]}
                        after={comparing[1]}
                        onGallery={() => setViewing((open) => open && { ...open, comparing: false })}
                        onClose={() => setViewing(null)}
                    />
                ) : (
                    viewing &&
                    viewing.photos.length > 0 && (
                        <PhotoGallery photos={viewing.photos} onClose={() => setViewing(null)} />
                    )
                )}

                <Dialog open={deleting !== null} onOpenChange={(open) => !open && setDeleting(null)}>
                    <DialogContent className="w-[calc(100%-1rem)] max-w-sm rounded-2xl p-3 sm:w-full sm:p-6">
                        <div className="space-y-4">
                            <div className="mx-auto flex size-12 items-center justify-center rounded-full bg-red-50">
                                <Trash2 aria-hidden="true" className="size-6 text-red-500" />
                            </div>
                            <div className="text-center">
                                <DialogTitle className="font-serif text-lg font-semibold text-charcoal">
                                    Excluir Procedimento?
                                </DialogTitle>
                                <p className="mt-1 text-sm text-zinc-500">Esta ação não pode ser desfeita.</p>
                            </div>
                            <div className="flex gap-3 pt-2">
                                <button
                                    type="button"
                                    onClick={removeProcedure}
                                    disabled={removing}
                                    className="min-h-11 flex-1 rounded-xl bg-red-500 text-sm font-medium text-white disabled:opacity-60"
                                >
                                    Excluir
                                </button>
                                <button
                                    type="button"
                                    onClick={() => setDeleting(null)}
                                    className="min-h-11 flex-1 rounded-xl bg-zinc-100 text-sm font-medium text-zinc-600"
                                >
                                    Cancelar
                                </button>
                            </div>
                        </div>
                    </DialogContent>
                </Dialog>

                {/* Archiving, not deleting: the signed records have to be kept */}
                <div className="flex flex-col gap-2 border-t border-zinc-100 pt-6 sm:flex-row sm:items-center">
                    <p className="flex-1 text-xs text-zinc-400">
                        {retentionEndsAt
                            ? `Documentos assinados sob guarda legal até ${retentionEndsAt}.`
                            : 'Nenhum documento assinado sob guarda legal.'}
                    </p>
                    <button
                        type="button"
                        onClick={archive}
                        className="flex cursor-pointer items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-[#C18080]"
                    >
                        <Archive aria-hidden="true" className="size-3.5" />
                        Arquivar paciente
                    </button>
                </div>
            </div>
        </AppLayout>
    );
}

const missingItemClasses = 'flex items-center gap-2 text-sm text-amber-700 transition-colors hover:text-amber-900';

/** Each pending item leads to the page that resolves it; a missing return has none. */
function MissingItemLink({
    item,
    patientId,
    latestProcedureId,
    onUpload,
}: {
    item: MissingItem;
    patientId: number;
    latestProcedureId: number | null;
    onUpload: () => void;
}) {
    const content = (
        <>
            <span className="size-1.5 shrink-0 rounded-full bg-amber-400" />
            {item.label}
            <ArrowRight aria-hidden="true" className="ml-auto size-3" />
        </>
    );

    if (item.type === 'anamnese') {
        return (
            <Link href={`/patients/${patientId}/agreements/anamnese`} className={missingItemClasses}>
                {content}
            </Link>
        );
    }

    if (item.type === 'image_auth') {
        return (
            <Link href={`/patients/${patientId}/agreements/image-authorization`} className={missingItemClasses}>
                {content}
            </Link>
        );
    }

    if (item.type === 'unsigned_agreement' && latestProcedureId !== null) {
        return (
            <Link href={`/procedures/${latestProcedureId}/agreement`} className={missingItemClasses}>
                {content}
            </Link>
        );
    }

    if (item.type === 'photo_antes' || item.type === 'photo_depois') {
        return (
            <button type="button" onClick={onUpload} className={`${missingItemClasses} w-full text-left`}>
                {content}
            </button>
        );
    }

    return (
        <span className="flex items-center gap-2 text-sm text-amber-700">
            <span className="size-1.5 shrink-0 rounded-full bg-amber-400" />
            {item.label}
        </span>
    );
}

function TimelineEntry({
    patientId,
    procedure,
    recentProducts,
    today,
    uploading,
    onUpload,
    onDelete,
    onView,
}: {
    patientId: number;
    procedure: Procedure;
    recentProducts: ProductEntry[];
    today: string;
    uploading: boolean;
    onUpload: (open: boolean) => void;
    onDelete: () => void;
    onView: (comparing: boolean) => void;
}) {
    const pair = comparisonPair(procedure.gallery);

    return (
        <article
            data-procedure={procedure.id}
            className="overflow-hidden rounded-2xl border border-zinc-100 bg-white shadow-sm"
        >
            <div className="flex items-start gap-2 p-4 pb-3">
                <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                        <span
                            className={`rounded-full px-2 py-0.5 text-xs font-medium ${categoryTones[procedure.category]}`}
                        >
                            {procedure.categoryLabel}
                        </span>
                        {procedure.price && <span className="text-xs text-zinc-400">{procedure.price}</span>}
                    </div>
                    <h3 className="mt-1.5 font-serif font-semibold text-charcoal">{procedure.title}</h3>
                    <p className="mt-0.5 text-xs text-zinc-400">{procedure.date}</p>
                    {procedure.description && (
                        <p className="mt-2 text-sm leading-relaxed text-zinc-500">{procedure.description}</p>
                    )}
                </div>
                <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                        <button
                            type="button"
                            aria-label={`Ações de ${procedure.title}`}
                            className="flex size-8 shrink-0 items-center justify-center rounded-lg text-zinc-400 transition-colors hover:bg-zinc-50"
                        >
                            <EllipsisVertical aria-hidden="true" className="size-4" />
                        </button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end">
                        <DropdownMenuItem asChild>
                            <Link href={`/patients/${patientId}/procedures/${procedure.id}/edit`}>
                                <Pencil aria-hidden="true" />
                                Editar
                            </Link>
                        </DropdownMenuItem>
                        {procedure.category !== 'other' && (
                            <DropdownMenuItem asChild>
                                <Link href={`/procedures/${procedure.id}/agreement`}>
                                    <FileText aria-hidden="true" />
                                    Termo de Consentimento
                                </Link>
                            </DropdownMenuItem>
                        )}
                        <DropdownMenuSeparator />
                        <DropdownMenuItem variant="destructive" onSelect={onDelete}>
                            <Trash2 aria-hidden="true" />
                            Excluir
                        </DropdownMenuItem>
                    </DropdownMenuContent>
                </DropdownMenu>
            </div>

            {pair && (
                <div className="px-4 pb-3">
                    <div className="relative grid aspect-[2/1] grid-cols-2 gap-1 overflow-hidden rounded-xl">
                        {pair.map((photo, side) => (
                            <button
                                key={photo.url}
                                type="button"
                                onClick={() => onView(true)}
                                aria-label="Comparar antes e depois"
                                className="group relative overflow-hidden"
                            >
                                <img
                                    src={photo.url}
                                    alt={photo.name}
                                    loading="lazy"
                                    className="h-full w-full object-cover transition-transform duration-300 group-active:scale-[1.02]"
                                />
                                <div className="absolute inset-0 bg-gradient-to-t from-black/50 to-transparent" />
                                <span
                                    className={`absolute bottom-2 text-[10px] font-semibold tracking-widest text-white uppercase ${side === 0 ? 'left-2' : 'right-2'}`}
                                >
                                    {photo.name}
                                </span>
                            </button>
                        ))}
                        <div className="pointer-events-none absolute inset-y-0 left-1/2 flex -translate-x-1/2 flex-col items-center justify-center gap-1">
                            <div className="w-px flex-1 bg-white/60" />
                            <button
                                type="button"
                                onClick={() => onView(true)}
                                aria-label="Comparar antes e depois"
                                className="pointer-events-auto flex size-8 items-center justify-center rounded-full bg-white shadow-lg transition-transform hover:scale-110"
                            >
                                <ArrowLeftRight aria-hidden="true" className="size-3.5 text-[#C18080]" />
                            </button>
                            <div className="w-px flex-1 bg-white/60" />
                        </div>
                    </div>
                </div>
            )}

            {procedure.photos.length > 0 && (
                <div className="flex flex-wrap items-center gap-2 px-4 pb-3">
                    {procedure.photos.map((photo) => (
                        <button
                            key={photo.label}
                            type="button"
                            onClick={() => onView(false)}
                            className={`inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-medium transition-opacity hover:opacity-80 ${photoTones[photo.label]}`}
                        >
                            <span>{photo.count}</span>
                            <span>{photo.name}</span>
                        </button>
                    ))}
                    <button
                        type="button"
                        onClick={() => onView(false)}
                        className="ml-auto flex items-center gap-1 text-xs font-medium text-[#C18080] transition-colors hover:text-[#A96A6A]"
                    >
                        <Images aria-hidden="true" className="size-3.5" />
                        Ver todas
                    </button>
                </div>
            )}

            {uploading ? (
                <PhotoUpload patientId={patientId} procedureId={procedure.id} onClose={() => onUpload(false)} />
            ) : procedure.photos.length === 0 ? (
                <div className="px-4 pb-4">
                    <button
                        type="button"
                        onClick={() => onUpload(true)}
                        className="flex w-full items-center justify-center gap-2 rounded-xl border border-dashed border-[#DBCAC5] bg-[#FAF5F5] py-4 text-sm font-medium text-[#C18080] transition-colors hover:bg-[#F3ECEC]"
                    >
                        <Camera aria-hidden="true" className="size-4" />
                        Adicionar fotos
                    </button>
                </div>
            ) : (
                <div className="border-t border-zinc-50 px-4 py-2.5">
                    <button
                        type="button"
                        onClick={() => onUpload(true)}
                        className="flex items-center gap-1.5 text-xs text-zinc-400 transition-colors hover:text-[#C18080]"
                    >
                        <Plus aria-hidden="true" className="size-3.5" />
                        Adicionar mais fotos
                    </button>
                </div>
            )}

            <ProcedureProducts
                patientId={patientId}
                procedureId={procedure.id}
                products={procedure.products}
                recent={recentProducts}
            />

            <ProcedureReturns
                patientId={patientId}
                procedureId={procedure.id}
                returns={procedure.returns}
                today={today}
            />
        </article>
    );
}
