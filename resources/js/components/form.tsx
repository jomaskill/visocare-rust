import { Eye, EyeOff } from 'lucide-react';
import {
    type ButtonHTMLAttributes,
    type InputHTMLAttributes,
    type ReactNode,
    type SelectHTMLAttributes,
    type TextareaHTMLAttributes,
    useState,
} from 'react';

import { cn } from '@/lib/utils';

/**
 * Form primitives matching what Flux renders in the Livewire app: the field
 * grid, label, outline input, description and error message...
 */
const controlClasses =
    'block w-full appearance-none rounded-lg border border-zinc-200 border-b-zinc-300/80 bg-white text-base leading-[1.375rem] text-zinc-700 shadow-xs placeholder-zinc-400 sm:text-sm';

export function Field({ className, children }: { className?: string; children: ReactNode }) {
    return <div className={cn('grid gap-2', className)}>{children}</div>;
}

export function Label({ htmlFor, children }: { htmlFor?: string; children: ReactNode }) {
    return (
        <label htmlFor={htmlFor} className="inline-flex items-center text-sm font-medium text-zinc-800">
            {children}
        </label>
    );
}

export function Optional() {
    return <span className="ms-1 font-normal text-zinc-400">(opcional)</span>;
}

export function Description({ children }: { children: ReactNode }) {
    return <p className="text-sm text-zinc-500">{children}</p>;
}

export function FieldError({ children }: { children?: string }) {
    if (!children) {
        return null;
    }

    return (
        <div role="alert" aria-live="polite" className="text-sm font-medium text-red-500">
            {children}
        </div>
    );
}

export function Input({ invalid, className, ...props }: InputHTMLAttributes<HTMLInputElement> & { invalid?: boolean }) {
    return (
        <input
            aria-invalid={invalid || undefined}
            className={cn(controlClasses, 'h-10 px-3 py-2', invalid && 'border-red-500 shadow-none', className)}
            {...props}
        />
    );
}

export function PasswordInput({
    invalid,
    className,
    ...props
}: Omit<InputHTMLAttributes<HTMLInputElement>, 'type'> & { invalid?: boolean }) {
    const [visible, setVisible] = useState(false);

    return (
        <div className="relative">
            <Input
                type={visible ? 'text' : 'password'}
                invalid={invalid}
                className={cn('pe-10', className)}
                {...props}
            />
            <button
                type="button"
                onClick={() => setVisible((open) => !open)}
                aria-label={visible ? 'Ocultar senha' : 'Mostrar senha'}
                aria-pressed={visible}
                className="absolute end-1.5 top-1/2 flex size-8 -translate-y-1/2 items-center justify-center rounded-md text-zinc-400 transition-colors hover:bg-zinc-800/5 hover:text-zinc-800"
            >
                {visible ? (
                    <EyeOff aria-hidden="true" className="size-4" />
                ) : (
                    <Eye aria-hidden="true" className="size-4" />
                )}
            </button>
        </div>
    );
}

export function Textarea({
    invalid,
    className,
    ...props
}: TextareaHTMLAttributes<HTMLTextAreaElement> & { invalid?: boolean }) {
    return (
        <textarea
            aria-invalid={invalid || undefined}
            className={cn(controlClasses, 'resize-none px-3 py-2', invalid && 'border-red-500 shadow-none', className)}
            {...props}
        />
    );
}

export function Select({
    invalid,
    className,
    children,
    ...props
}: SelectHTMLAttributes<HTMLSelectElement> & { invalid?: boolean }) {
    return (
        <div className="relative">
            <select
                aria-invalid={invalid || undefined}
                className={cn(
                    controlClasses,
                    'h-10 py-2 ps-3 pe-10',
                    invalid && 'border-red-500 shadow-none',
                    className,
                )}
                {...props}
            >
                {children}
            </select>
            <svg
                aria-hidden="true"
                className="pointer-events-none absolute end-3 top-1/2 size-4 -translate-y-1/2 text-zinc-400"
                fill="none"
                viewBox="0 0 24 24"
                strokeWidth={1.5}
                stroke="currentColor"
            >
                <path strokeLinecap="round" strokeLinejoin="round" d="m19.5 8.25-7.5 7.5-7.5-7.5" />
            </svg>
        </div>
    );
}

export function PrimaryButton({
    className,
    children,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { children: ReactNode }) {
    return (
        <button
            type="button"
            className={cn(
                'rounded-xl bg-deep-rose px-6 py-2.5 text-sm font-medium text-white transition-all active:scale-95 disabled:opacity-60',
                className,
            )}
            {...props}
        >
            {children}
        </button>
    );
}
