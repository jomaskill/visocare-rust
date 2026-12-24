import { useState } from 'react';

const forehead = [
    [1080, 262],
    [1184, 222],
    [1288, 210],
    [1392, 222],
    [1496, 262],
    [1150, 340],
    [1288, 318],
    [1426, 340],
];
const glabella = [
    [1288, 520],
    [1236, 466],
    [1340, 466],
];
const eyes = [
    [862, 545],
    [846, 604],
    [866, 663],
    [1714, 545],
    [1730, 604],
    [1710, 663],
];

/**
 * The product's own before/marking comparison, run on a line drawing. The
 * range input covers the drawing, so dragging, tapping and the arrow keys all
 * move the divider.
 */
export default function FaceComparison() {
    const [position, setPosition] = useState(50);

    return (
        <div className="relative isolate aspect-square w-full touch-pan-y overflow-hidden bg-blush select-none sm:aspect-[4/3] lg:aspect-auto xl:min-h-[44rem]">
            <img
                src="/face-draw.webp"
                alt=""
                width={2816}
                height={1536}
                className="absolute inset-0 size-full object-cover mix-blend-multiply"
            />

            <div className="absolute inset-0 isolate bg-wine" style={{ clipPath: `inset(0 0 0 ${position}%)` }}>
                <img
                    src="/face-draw.webp"
                    alt=""
                    width={2816}
                    height={1536}
                    className="absolute inset-0 size-full object-cover mix-blend-screen invert"
                />
                <svg
                    aria-hidden="true"
                    viewBox="0 0 2816 1536"
                    preserveAspectRatio="xMidYMid slice"
                    className="absolute inset-0 size-full"
                >
                    <g transform="scale(1.0932)">
                        <g fill="none" stroke="#efd3cf" strokeWidth="3" strokeDasharray="10 9">
                            <path d="M1080 262Q1288 160 1496 262M1150 340Q1288 296 1426 340" />
                            <path d="M1236 466 1288 520 1340 466" />
                            <path d="M862 545Q830 604 866 663M1714 545Q1746 604 1710 663" />
                        </g>
                        <g fill="#efd3cf">
                            {[...forehead, ...glabella, ...eyes].map(([x, y]) => (
                                <circle key={`${x}-${y}`} cx={x} cy={y} r="13" />
                            ))}
                        </g>
                        <g fill="#ffffff" fontSize="38" fontWeight="600">
                            <text x="1520" y="250">
                                4U
                            </text>
                            <text x="1362" y="450">
                                3U
                            </text>
                            <text x="1660" y="735">
                                2U
                            </text>
                        </g>
                    </g>
                </svg>
            </div>

            <input
                type="range"
                min={0}
                max={100}
                value={position}
                onChange={(event) => setPosition(Number(event.target.value))}
                aria-label="Comparar a foto de antes com a de marcação"
                aria-valuetext={`${position}% antes, ${100 - position}% marcação`}
                className="peer absolute inset-0 z-10 size-full cursor-ew-resize touch-pan-y opacity-0"
            />

            <div
                aria-hidden="true"
                style={{ left: `${position}%` }}
                className="pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-white outline-offset-4 outline-ink peer-focus-visible:outline-2"
            >
                <span className="absolute top-[89%] left-1/2 grid size-12 -translate-1/2 place-items-center rounded-full bg-white text-ink">
                    <svg viewBox="0 0 24 24" className="size-6" fill="none" stroke="currentColor" strokeWidth="2">
                        <path d="m8 7-5 5 5 5M16 7l5 5-5 5" />
                    </svg>
                </span>
            </div>

            <p
                className={`pointer-events-none absolute bottom-5 left-5 font-semibold text-ink transition-opacity ${position < 20 ? 'opacity-0' : ''}`}
            >
                Antes
            </p>
            <p
                className={`pointer-events-none absolute right-5 bottom-5 font-semibold text-white transition-opacity ${position > 78 ? 'opacity-0' : ''}`}
            >
                Marcação
            </p>
        </div>
    );
}
