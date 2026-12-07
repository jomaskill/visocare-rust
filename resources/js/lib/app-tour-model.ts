export interface AnchorBox {
    width: number;
    height: number;
    display: string;
    visibility: string;
}

export type Continuation = 'drive' | 'navigate' | 'complete';

/** The sidebar and the mobile bar both carry each nav anchor; only one is on screen. */
export const isVisibleAnchor = ({ width, height, display, visibility }: AnchorBox): boolean =>
    width > 0 && height > 0 && display !== 'none' && visibility !== 'hidden';

/** A page with no visible anchors is skipped rather than shown as an empty tour. */
export function resolveContinuation(stepCount: number, followingPage: string | null | undefined): Continuation {
    if (stepCount > 0) {
        return 'drive';
    }

    if (followingPage) {
        return 'navigate';
    }

    return 'complete';
}
