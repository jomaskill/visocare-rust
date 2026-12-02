import { useEffect, useRef, useState } from 'react';

import { Description, Field, FieldError, Input, Label, Select } from '@/components/form';
import { cn } from '@/lib/utils';
import { formatCep, formatCpf } from '@/lib/masks';

export interface IdentityValues {
    cpf: string;
    birth_date: string;
    cep: string;
    logradouro: string;
    numero: string;
    complemento: string;
    bairro: string;
    cidade: string;
    uf: string;
}

export const blankIdentity: IdentityValues = {
    cpf: '',
    birth_date: '',
    cep: '',
    logradouro: '',
    numero: '',
    complemento: '',
    bairro: '',
    cidade: '',
    uf: '',
};

const ufs = [
    'AC',
    'AL',
    'AP',
    'AM',
    'BA',
    'CE',
    'DF',
    'ES',
    'GO',
    'MA',
    'MT',
    'MS',
    'MG',
    'PA',
    'PB',
    'PR',
    'PE',
    'PI',
    'RJ',
    'RN',
    'RS',
    'RO',
    'RR',
    'SC',
    'SP',
    'SE',
    'TO',
];

interface Props {
    values: IdentityValues;
    errors: Partial<Record<keyof IdentityValues, string>>;
    onChange: (field: keyof IdentityValues, value: string) => void;
    compact?: boolean;
}

/**
 * The Livewire `x-patient-identity-fields`: CPF, date of birth and the
 * address, with the street, district, city and state filled from the CEP.
 */
export function PatientIdentityFields({ values, errors, onChange, compact = false }: Props) {
    const cep = useCepLookup(values.cep, (address) => {
        (['logradouro', 'bairro', 'cidade', 'uf'] as const).forEach((field) => onChange(field, address[field]));
    });

    const size = compact ? 'h-8 py-1.5 text-sm' : undefined;
    const grid = cn('grid grid-cols-1', compact ? 'gap-2 min-[390px]:grid-cols-2' : 'gap-4 sm:grid-cols-2');
    const wide = compact ? 'min-[390px]:col-span-2' : 'sm:col-span-2';

    function text(field: keyof IdentityValues, label: string, placeholder: string, className?: string) {
        return (
            <Field className={className}>
                <Label htmlFor={field}>{label}</Label>
                <Input
                    id={field}
                    value={values[field]}
                    onChange={(event) => onChange(field, event.target.value)}
                    placeholder={placeholder}
                    invalid={!!errors[field]}
                    className={size}
                />
                <FieldError>{errors[field]}</FieldError>
            </Field>
        );
    }

    return (
        <div className={compact ? 'space-y-2' : 'space-y-4'}>
            <div className={grid}>
                <Field>
                    <Label htmlFor="cpf">CPF</Label>
                    <Input
                        id="cpf"
                        value={values.cpf}
                        onChange={(event) => onChange('cpf', formatCpf(event.target.value))}
                        placeholder="000.000.000-00"
                        inputMode="numeric"
                        invalid={!!errors.cpf}
                        className={size}
                    />
                    <FieldError>{errors.cpf}</FieldError>
                </Field>

                <Field>
                    <Label htmlFor="birth_date">Data de nascimento</Label>
                    <Input
                        id="birth_date"
                        type="date"
                        value={values.birth_date}
                        onChange={(event) => onChange('birth_date', event.target.value)}
                        invalid={!!errors.birth_date}
                        className={size}
                    />
                    {!compact && (
                        <Description>Usada para conferir a identidade do paciente na assinatura por link.</Description>
                    )}
                    <FieldError>{errors.birth_date}</FieldError>
                </Field>
            </div>

            <div className={grid}>
                <Field>
                    <Label htmlFor="cep">CEP</Label>
                    <Input
                        id="cep"
                        value={values.cep}
                        onChange={(event) => onChange('cep', formatCep(event.target.value))}
                        placeholder="00000-000"
                        inputMode="numeric"
                        invalid={!!(errors.cep || cep.error)}
                        className={size}
                    />
                    <FieldError>{errors.cep ?? cep.error ?? undefined}</FieldError>
                    {cep.searching && <p className="text-xs text-zinc-400">Buscando endereço…</p>}
                </Field>

                {text('logradouro', 'Logradouro', 'Rua, avenida, travessa...', wide)}
                {text('numero', 'Número', '123')}
                {text('complemento', 'Complemento', 'Apto, bloco... (opcional)')}
                {text('bairro', 'Bairro', 'Centro')}
                {text('cidade', 'Cidade', 'São Paulo')}

                <Field>
                    <Label htmlFor="uf">UF</Label>
                    <Select
                        id="uf"
                        value={values.uf}
                        onChange={(event) => onChange('uf', event.target.value)}
                        invalid={!!errors.uf}
                        className={size}
                    >
                        <option value="">Selecione</option>
                        {ufs.map((uf) => (
                            <option key={uf} value={uf}>
                                {uf}
                            </option>
                        ))}
                    </Select>
                    <FieldError>{errors.uf}</FieldError>
                </Field>
            </div>
        </div>
    );
}

interface CepAddress {
    logradouro: string;
    bairro: string;
    cidade: string;
    uf: string;
}

/** Looks the CEP up 500 ms after the eighth digit, like the Livewire field. */
function useCepLookup(cep: string, onFound: (address: CepAddress) => void) {
    const [searching, setSearching] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const found = useRef(onFound);
    found.current = onFound;

    useEffect(() => {
        setError(null);

        const digits = cep.replace(/\D/g, '');

        if (digits.length !== 8) {
            return;
        }

        const controller = new AbortController();
        const timeout = window.setTimeout(async () => {
            setSearching(true);

            try {
                const response = await fetch(`/cep/${digits}`, {
                    headers: { Accept: 'application/json' },
                    signal: controller.signal,
                });
                const body: { address: CepAddress | null; error: string | null } = await response.json();

                if (body.address) {
                    found.current(body.address);
                }

                setError(body.error);
            } catch {
                if (!controller.signal.aborted) {
                    setError('Não foi possível buscar o endereço agora. Preencha manualmente.');
                }
            } finally {
                setSearching(false);
            }
        }, 500);

        return () => {
            window.clearTimeout(timeout);
            controller.abort();
        };
    }, [cep]);

    return { searching, error };
}
