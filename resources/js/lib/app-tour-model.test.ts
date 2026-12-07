import { describe, expect, test } from 'vite-plus/test';

import { isVisibleAnchor, resolveContinuation } from './app-tour-model';

describe('isVisibleAnchor', () => {
    test('accepts a visible element', () => {
        expect(isVisibleAnchor({ width: 100, height: 40, display: 'block', visibility: 'visible' })).toBe(true);
    });

    test('rejects a zero-width element', () => {
        expect(isVisibleAnchor({ width: 0, height: 40, display: 'block', visibility: 'visible' })).toBe(false);
    });

    test('rejects a zero-height element', () => {
        expect(isVisibleAnchor({ width: 100, height: 0, display: 'block', visibility: 'visible' })).toBe(false);
    });

    test('rejects a display none element', () => {
        expect(isVisibleAnchor({ width: 100, height: 40, display: 'none', visibility: 'visible' })).toBe(false);
    });

    test('rejects a hidden-visibility element', () => {
        expect(isVisibleAnchor({ width: 100, height: 40, display: 'block', visibility: 'hidden' })).toBe(false);
    });
});

describe('resolveContinuation', () => {
    test('drives when steps exist', () => {
        expect(resolveContinuation(2, 'patients')).toBe('drive');
        expect(resolveContinuation(1, null)).toBe('drive');
    });

    test('navigates when empty and a following page exists', () => {
        expect(resolveContinuation(0, 'patients')).toBe('navigate');
    });

    test('completes when empty with no following page', () => {
        expect(resolveContinuation(0, null)).toBe('complete');
        expect(resolveContinuation(0, undefined)).toBe('complete');
    });
});
