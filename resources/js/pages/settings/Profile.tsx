import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';

import { Badge } from '@/components/badge';
import {
    Description,
    Field,
    FieldError,
    Input,
    Label,
    Optional,
    PasswordInput,
    PrimaryButton,
    Select,
} from '@/components/form';
import { SignaturePad } from '@/components/signature-pad';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog';
import AppLayout from '@/layouts/app';
import { formatCpf } from '@/lib/masks';

interface Council {
    value: string;
    acronym: string;
    label: string;
    registrationExample: string;
}

interface Props {
    councils: Council[];
    plan: string;
    retainedPatients: number;
    profile: {
        name: string;
        title: string | null;
        council: string | null;
        councilRegistration: string | null;
        cpf: string | null;
        signatureData: string | null;
    };
    electronicTerms: {
        text: string;
        version: string;
        acceptedAt: string | null;
    };
}

const tabs = [
    { key: 'profile', label: 'Perfil' },
    { key: 'security', label: 'Segurança' },
    { key: 'integrations', label: 'Integrações' },
    { key: 'subscription', label: 'Plano' },
] as const;

type TabKey = (typeof tabs)[number]['key'];

export default function Profile({ councils, plan, retainedPatients, profile, electronicTerms }: Props) {
    const [tab, setTab] = useState<TabKey>('profile');

    return (
        <AppLayout current="painel">
            <div className="mx-auto max-w-4xl space-y-6 pb-10">
                <div>
                    <h1 className="font-serif text-2xl font-semibold text-charcoal">Configurações</h1>
                    <p className="mt-0.5 text-sm text-zinc-400">
                        Gerencie seu perfil, sua assinatura e a segurança da conta
                    </p>
                </div>

                <div className="overflow-x-auto pb-1">
                    <div
                        role="tablist"
                        aria-label="Seções das configurações"
                        className="inline-flex min-w-max gap-1 rounded-2xl border border-muted-beige bg-white p-1 shadow-sm"
                    >
                        {tabs.map((item) => (
                            <button
                                key={item.key}
                                type="button"
                                role="tab"
                                id={`settings-tab-${item.key}`}
                                aria-controls={`settings-panel-${item.key}`}
                                aria-selected={tab === item.key}
                                tabIndex={tab === item.key ? 0 : -1}
                                onClick={() => setTab(item.key)}
                                className={`min-h-11 rounded-xl px-5 py-2.5 text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-deep-rose ${
                                    tab === item.key
                                        ? 'bg-deep-rose text-white shadow-sm'
                                        : 'text-zinc-500 hover:bg-rose-quartz hover:text-charcoal'
                                }`}
                            >
                                {item.label}
                            </button>
                        ))}
                    </div>
                </div>

                {tab === 'profile' && (
                    <section
                        id="settings-panel-profile"
                        role="tabpanel"
                        aria-labelledby="settings-tab-profile"
                        className="space-y-6"
                    >
                        <ProfessionalData councils={councils} profile={profile} />
                        <ElectronicTerms terms={electronicTerms} />
                        <ProfessionalSignature signatureData={profile.signatureData} />
                    </section>
                )}

                {tab === 'security' && (
                    <section
                        id="settings-panel-security"
                        role="tabpanel"
                        aria-labelledby="settings-tab-security"
                        className="space-y-6"
                    >
                        <PasswordForm />
                        <Card>
                            <CardTitle>Autenticação em dois fatores</CardTitle>
                            <p className="text-sm text-zinc-500">
                                A autenticação em dois fatores e a conta Google ainda não foram portadas para esta
                                versão.
                            </p>
                        </Card>
                        <DeleteAccount retainedPatients={retainedPatients} />
                    </section>
                )}

                {tab === 'integrations' && (
                    <Placeholder
                        tab="integrations"
                        title="Integrações"
                        body="A conexão com o Google Agenda ainda não foi portada para esta versão."
                    />
                )}

                {tab === 'subscription' && (
                    <section
                        id="settings-panel-subscription"
                        role="tabpanel"
                        aria-labelledby="settings-tab-subscription"
                        className="space-y-6"
                    >
                        <Card>
                            <div className="flex items-center justify-between">
                                <div>
                                    <CardTitle>Seu plano</CardTitle>
                                    <p className="mt-0.5 text-xs text-zinc-400">O plano associado à sua conta</p>
                                </div>
                                <Badge color="rose">{plan}</Badge>
                            </div>
                            <p className="text-sm text-zinc-500">
                                A gestão e a cobrança da assinatura estarão disponíveis em breve.
                            </p>
                        </Card>
                    </section>
                )}
            </div>
        </AppLayout>
    );
}

function Card({ children }: { children: React.ReactNode }) {
    return <div className="space-y-5 rounded-2xl border border-zinc-100 bg-white p-5 shadow-sm">{children}</div>;
}

function CardTitle({ children }: { children: React.ReactNode }) {
    return <h2 className="font-serif text-base font-semibold text-charcoal">{children}</h2>;
}

function ProfessionalData({ councils, profile }: Pick<Props, 'councils' | 'profile'>) {
    const { data, setData, patch, processing, errors } = useForm({
        name: profile.name,
        title: profile.title ?? '',
        council: profile.council ?? '',
        council_registration: profile.councilRegistration ?? '',
        cpf: profile.cpf ?? '',
    });

    const selected = councils.find((council) => council.value === data.council);

    return (
        <Card>
            <CardTitle>Dados do Profissional</CardTitle>

            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <Field className="sm:col-span-2">
                    <Label htmlFor="name">Nome completo</Label>
                    <Input
                        id="name"
                        value={data.name}
                        onChange={(event) => setData('name', event.target.value)}
                        placeholder="Nome Sobrenome"
                        invalid={!!errors.name}
                        required
                    />
                    <FieldError>{errors.name}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="title">
                        Título <Optional />
                    </Label>
                    <Input
                        id="title"
                        value={data.title}
                        onChange={(event) => setData('title', event.target.value)}
                        placeholder="Ex.: Dr., Dra., Prof."
                        invalid={!!errors.title}
                    />
                    <FieldError>{errors.title}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="council">Conselho profissional</Label>
                    <Select
                        id="council"
                        value={data.council}
                        onChange={(event) => setData('council', event.target.value)}
                        invalid={!!errors.council}
                    >
                        <option value="">Selecione o conselho</option>
                        {councils.map((council) => (
                            <option key={council.value} value={council.value}>
                                {council.acronym} — {council.label}
                            </option>
                        ))}
                    </Select>
                    <FieldError>{errors.council}</FieldError>
                </Field>

                <Field className="sm:col-span-2">
                    <Label htmlFor="council_registration">Registro profissional</Label>
                    <Input
                        id="council_registration"
                        value={data.council_registration}
                        onChange={(event) => setData('council_registration', event.target.value)}
                        placeholder={selected ? `Ex.: ${selected.registrationExample}` : 'Selecione o conselho acima'}
                        maxLength={50}
                        invalid={!!errors.council_registration}
                        required
                    />
                    <Description>
                        O conselho selecionado e o registro aparecem nos documentos assinados e na evidência de cada
                        assinatura.
                    </Description>
                    <FieldError>{errors.council_registration}</FieldError>
                </Field>

                <Field className="sm:col-span-2">
                    <Label htmlFor="cpf">CPF</Label>
                    <Input
                        id="cpf"
                        value={data.cpf}
                        onChange={(event) => setData('cpf', formatCpf(event.target.value))}
                        placeholder="000.000.000-00"
                        inputMode="numeric"
                        invalid={!!errors.cpf}
                    />
                    <Description>
                        Identifica você como signatário nos contratos que assina junto com o paciente.
                    </Description>
                    <FieldError>{errors.cpf}</FieldError>
                </Field>
            </div>

            <PrimaryButton onClick={() => patch('/settings/profile')} disabled={processing}>
                Salvar dados
            </PrimaryButton>
        </Card>
    );
}

function PasswordForm() {
    const { data, setData, put, processing, errors, reset } = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();

        put('/settings/password', {
            preserveState: true,
            preserveScroll: true,
            onFinish: () => reset(),
        });
    }

    return (
        <Card>
            <div>
                <CardTitle>Senha</CardTitle>
                <p className="mt-0.5 text-xs text-zinc-400">
                    Verifique se sua conta está usando uma senha longa e aleatória para permanecer segura
                </p>
            </div>

            <form onSubmit={submit} className="space-y-6">
                <Field>
                    <Label htmlFor="current_password">Senha atual</Label>
                    <PasswordInput
                        id="current_password"
                        value={data.current_password}
                        onChange={(event) => setData('current_password', event.target.value)}
                        autoComplete="current-password"
                        invalid={!!errors.current_password}
                        required
                    />
                    <FieldError>{errors.current_password}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="password">Nova senha</Label>
                    <PasswordInput
                        id="password"
                        value={data.password}
                        onChange={(event) => setData('password', event.target.value)}
                        autoComplete="new-password"
                        invalid={!!errors.password}
                        required
                    />
                    <FieldError>{errors.password}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="password_confirmation">Confirmar senha</Label>
                    <PasswordInput
                        id="password_confirmation"
                        value={data.password_confirmation}
                        onChange={(event) => setData('password_confirmation', event.target.value)}
                        autoComplete="new-password"
                        required
                    />
                </Field>

                <PrimaryButton type="submit" disabled={processing}>
                    Salvar
                </PrimaryButton>
            </form>
        </Card>
    );
}

function DeleteAccount({ retainedPatients }: { retainedPatients: number }) {
    const [open, setOpen] = useState(false);
    const { data, setData, delete: destroy, processing, errors, reset, clearErrors } = useForm({ password: '' });

    function submit(event: React.FormEvent) {
        event.preventDefault();

        destroy('/settings/account', {
            preserveScroll: true,
            onFinish: () => reset(),
        });
    }

    function toggle(next: boolean) {
        setOpen(next);

        if (!next) {
            reset();
            clearErrors();
        }
    }

    return (
        <Card>
            <div>
                <CardTitle>Excluir conta</CardTitle>
                <p className="mt-0.5 text-xs text-zinc-400">Exclua sua conta e todos os seus recursos</p>
            </div>

            <button
                type="button"
                onClick={() => toggle(true)}
                className="rounded-xl bg-red-600 px-6 py-2.5 text-sm font-medium text-white transition-all hover:bg-red-700 active:scale-95"
            >
                Excluir conta
            </button>

            <Dialog open={open} onOpenChange={toggle}>
                <DialogContent className="w-[calc(100%-1rem)] max-w-lg rounded-2xl p-3 sm:w-full sm:p-6">
                    <form onSubmit={submit} className="space-y-6">
                        <div className="space-y-2">
                            <DialogTitle className="text-lg font-semibold text-zinc-800">
                                Tem certeza que quer excluir a sua conta?
                            </DialogTitle>
                            <DialogDescription className="text-sm text-zinc-500">
                                Uma vez excluída, todos os dados e recursos relativos a ela serão permanentemente
                                excluídos. Por favor informe a sua senha para confirmar que você deseja excluir
                                permanentemente a sua conta.
                            </DialogDescription>

                            {retainedPatients > 0 && (
                                <div className="mt-4 rounded-xl border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900">
                                    Você é responsável pela guarda dos documentos assinados de {retainedPatients}{' '}
                                    paciente(s), dentro do prazo legal. Enquanto isso, a conta não pode ser excluída.
                                </div>
                            )}
                        </div>

                        <Field>
                            <Label htmlFor="delete_account_password">Senha</Label>
                            <PasswordInput
                                id="delete_account_password"
                                value={data.password}
                                onChange={(event) => setData('password', event.target.value)}
                                autoComplete="current-password"
                                invalid={!!errors.password}
                            />
                            <FieldError>{errors.password}</FieldError>
                        </Field>

                        <div className="flex justify-end gap-2">
                            <button
                                type="button"
                                onClick={() => toggle(false)}
                                className="rounded-xl px-4 py-2 text-sm font-medium text-zinc-500 hover:bg-zinc-100"
                            >
                                Cancelar
                            </button>
                            <button
                                type="submit"
                                disabled={processing}
                                data-test="confirm-delete-user-button"
                                className="rounded-xl bg-red-600 px-4 py-2 text-sm font-medium text-white transition-all hover:bg-red-700 active:scale-95 disabled:opacity-60"
                            >
                                Excluir conta
                            </button>
                        </div>
                    </form>
                </DialogContent>
            </Dialog>
        </Card>
    );
}

function ElectronicTerms({ terms }: { terms: Props['electronicTerms'] }) {
    const { data, setData, post, processing, errors } = useForm({ accepted: false });

    return (
        <Card>
            <div className="flex items-center justify-between">
                <div>
                    <CardTitle>Assinatura Eletrônica</CardTitle>
                    <p className="mt-0.5 text-xs text-zinc-400">
                        Seu aceite do meio eletrônico, exigido de ambas as partes
                    </p>
                </div>
                {terms.acceptedAt ? <Badge color="green">Aceito</Badge> : <Badge color="amber">Pendente</Badge>}
            </div>

            {terms.acceptedAt ? (
                <div className="space-y-2 rounded-xl border border-zinc-100 bg-zinc-50 p-4">
                    <p className="text-xs text-zinc-500">
                        Aceito em {terms.acceptedAt} (versão {terms.version}).
                    </p>
                    <p className="text-[11px] leading-relaxed text-zinc-500">{terms.text}</p>
                </div>
            ) : (
                <>
                    <div className="rounded-xl border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900">
                        Enquanto este aceite estiver pendente, não é possível assinar documentos na clínica.
                    </div>

                    <label className="flex cursor-pointer items-start gap-3 rounded-xl border border-muted-beige bg-rose-quartz p-3">
                        <input
                            type="checkbox"
                            checked={data.accepted}
                            onChange={(event) => setData('accepted', event.target.checked)}
                            className="mt-0.5 size-4 shrink-0 rounded border-muted-beige text-deep-rose focus:ring-deep-rose"
                        />
                        <span className="text-[13px] leading-relaxed text-zinc-600">{terms.text}</span>
                    </label>
                    <FieldError>{errors.accepted}</FieldError>

                    <PrimaryButton onClick={() => post('/settings/electronic-terms')} disabled={processing}>
                        Aceitar termo
                    </PrimaryButton>
                </>
            )}
        </Card>
    );
}

function ProfessionalSignature({ signatureData }: { signatureData: string | null }) {
    const [saving, setSaving] = useState(false);

    function save(dataUrl: string) {
        setSaving(true);

        router.put(
            '/settings/signature',
            { signature_data: dataUrl },
            { onFinish: () => setSaving(false), preserveScroll: true },
        );
    }

    function remove() {
        if (window.confirm('Remover assinatura salva?')) {
            router.delete('/settings/signature', { preserveScroll: true });
        }
    }

    return (
        <Card>
            <div className="flex items-center justify-between">
                <div>
                    <CardTitle>Assinatura Profissional</CardTitle>
                    <p className="mt-0.5 text-xs text-zinc-400">Usada na geração do Prontuário do paciente</p>
                </div>
                {signatureData ? (
                    <Badge color="green">Assinatura salva</Badge>
                ) : (
                    <Badge color="zinc">Não configurada</Badge>
                )}
            </div>

            {signatureData && (
                <>
                    <div className="flex items-center gap-4 rounded-xl border border-zinc-100 bg-zinc-50 p-4">
                        <img src={signatureData} alt="Assinatura" className="max-h-16 max-w-[200px] object-contain" />
                        <div className="flex-1" />
                        <button
                            type="button"
                            onClick={remove}
                            className="flex items-center gap-1 text-xs font-medium text-red-500 transition-colors hover:text-red-700"
                        >
                            <svg
                                aria-hidden="true"
                                className="size-3.5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.5}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0"
                                />
                            </svg>
                            Remover
                        </button>
                    </div>
                    <p className="text-xs text-zinc-400">Para atualizar, desenhe uma nova assinatura abaixo e salve.</p>
                </>
            )}

            <SignaturePad
                label={signatureData ? 'Nova assinatura' : 'Desenhe sua assinatura'}
                onCapture={save}
                saving={saving}
            />
        </Card>
    );
}

function Placeholder({ tab, title, body }: { tab: TabKey; title: string; body: string }) {
    return (
        <section id={`settings-panel-${tab}`} role="tabpanel" aria-labelledby={`settings-tab-${tab}`}>
            <Card>
                <CardTitle>{title}</CardTitle>
                <p className="text-sm text-zinc-500">{body}</p>
            </Card>
        </section>
    );
}
