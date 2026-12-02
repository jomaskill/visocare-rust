import { useCallback, useEffect, useRef, useState } from 'react';

const HEIGHT = 140;

/**
 * Draw-to-sign canvas. `onCapture` receives the PNG data URL; the parent
 * decides when to send it...
 */
export function SignaturePad({
    label,
    onCapture,
    saving,
}: {
    label: string;
    onCapture: (dataUrl: string) => void;
    saving: boolean;
}) {
    const canvasRef = useRef<HTMLCanvasElement>(null);
    const drawing = useRef(false);
    const [hasSignature, setHasSignature] = useState(false);

    const prepare = useCallback(() => {
        const canvas = canvasRef.current;
        const parent = canvas?.parentElement;

        if (!canvas || !parent) {
            return;
        }

        const width = parent.getBoundingClientRect().width;
        const ratio = window.devicePixelRatio || 1;

        canvas.width = width * ratio;
        canvas.height = HEIGHT * ratio;
        canvas.style.width = `${width}px`;
        canvas.style.height = `${HEIGHT}px`;

        const context = canvas.getContext('2d');

        if (!context) {
            return;
        }

        context.scale(ratio, ratio);
        context.strokeStyle = '#1a1a1a';
        context.lineWidth = 2;
        context.lineCap = 'round';
        context.lineJoin = 'round';
    }, []);

    useEffect(() => {
        prepare();

        window.addEventListener('resize', prepare);

        return () => window.removeEventListener('resize', prepare);
    }, [prepare]);

    function positionOf(event: React.PointerEvent<HTMLCanvasElement>) {
        const rect = event.currentTarget.getBoundingClientRect();

        return { x: event.clientX - rect.left, y: event.clientY - rect.top };
    }

    function start(event: React.PointerEvent<HTMLCanvasElement>) {
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);

        const context = canvasRef.current?.getContext('2d');

        if (!context) {
            return;
        }

        const { x, y } = positionOf(event);

        drawing.current = true;
        context.beginPath();
        context.moveTo(x, y);
    }

    function draw(event: React.PointerEvent<HTMLCanvasElement>) {
        if (!drawing.current) {
            return;
        }

        event.preventDefault();

        const context = canvasRef.current?.getContext('2d');

        if (!context) {
            return;
        }

        const { x, y } = positionOf(event);

        context.lineTo(x, y);
        context.stroke();
        setHasSignature(true);
    }

    function stop() {
        drawing.current = false;
    }

    function clear() {
        prepare();
        setHasSignature(false);
    }

    function capture() {
        const dataUrl = canvasRef.current?.toDataURL('image/png');

        if (hasSignature && dataUrl) {
            onCapture(dataUrl);
        }
    }

    return (
        <div>
            <div className="mb-2 flex items-center justify-between">
                <p className="text-sm font-medium text-charcoal">{label}</p>
                <button
                    type="button"
                    onClick={clear}
                    className="flex items-center gap-1 text-xs text-zinc-400 transition-colors hover:text-deep-rose"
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
                            d="M16.023 9.348h4.992v-.001M2.985 19.644v-4.992m0 0h4.992m-4.993 0 3.181 3.183a8.25 8.25 0 0 0 13.803-3.7M4.031 9.865a8.25 8.25 0 0 1 13.803-3.7l3.181 3.182m0-4.991v4.99"
                        />
                    </svg>
                    Limpar
                </button>
            </div>

            <div className="relative touch-none overflow-hidden rounded-xl border-2 border-dashed border-muted-beige bg-rose-quartz">
                <canvas
                    ref={canvasRef}
                    onPointerDown={start}
                    onPointerMove={draw}
                    onPointerUp={stop}
                    onPointerLeave={stop}
                    onPointerCancel={stop}
                    className="block w-full cursor-crosshair"
                />
                {!hasSignature && (
                    <p className="pointer-events-none absolute inset-0 flex items-center justify-center text-sm text-zinc-400 select-none">
                        Assine aqui
                    </p>
                )}
            </div>

            <button
                type="button"
                onClick={capture}
                disabled={!hasSignature || saving}
                className={`mt-3 w-full rounded-xl py-2.5 text-sm font-medium transition-all ${
                    hasSignature
                        ? 'bg-deep-rose text-white active:scale-95'
                        : 'cursor-not-allowed bg-zinc-100 text-zinc-400'
                }`}
            >
                Salvar assinatura
            </button>
        </div>
    );
}
