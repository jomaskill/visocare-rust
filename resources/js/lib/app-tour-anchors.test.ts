import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, test } from 'vite-plus/test';

const root = join(process.cwd(), 'resources/js');
const script = readFileSync(join(root, 'lib/app-tour.ts'), 'utf8');

function sources(dir: string): string[] {
    return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
        const path = join(dir, entry.name);

        if (entry.isDirectory()) {
            return sources(path);
        }

        return entry.name.endsWith('.tsx') ? [readFileSync(path, 'utf8')] : [];
    });
}

const referenced = new Set([...script.matchAll(/(?:step|panelStep)\(\s*'([a-z-]+)'/g)].map((match) => match[1]));

const anchors = new Set(
    sources(root).flatMap((source) => [
        ...[...source.matchAll(/data-tour="([a-z-]+)"/g)].map((match) => match[1]),
        ...[...source.matchAll(/data-tour=\{[^}]*'([a-z-]+)'/g)].map((match) => match[1]),
        ...[...source.matchAll(/'(nav-[a-z]+)'/g)].map((match) => match[1]),
    ]),
);

describe('guided tour anchors', () => {
    test('every step the script names is anchored on a page', () => {
        const missing = [...referenced].filter((name) => !anchors.has(name));

        expect(referenced.size).toBe(37);
        expect(missing).toEqual([]);
    });

    test('no page anchor is orphaned, apart from the menu links the tour walks', () => {
        const orphaned = [...anchors].filter((name) => !referenced.has(name) && !name.startsWith('nav-'));

        expect(orphaned).toEqual([]);
    });

    test('the dashboard explains Pendências before moving on to the agenda', () => {
        const metrics = script.search(/step\(\s*'dashboard-metrics'/);
        const agenda = script.search(/step\(\s*'nav-agenda'/);

        expect(metrics).toBeGreaterThan(-1);
        expect(metrics).toBeLessThan(agenda);
        expect(script).toContain('retornos em atraso, documentos não assinados e orçamentos em aberto');
    });

    test('settings opens each tab before highlighting its panel, in tab order', () => {
        const positions = ['profile', 'security', 'integrations', 'subscription'].map((tab) =>
            script.search(new RegExp(`panelStep\\(\\s*'settings-panel-${tab}',\\s*'${tab}'`)),
        );

        expect(positions.every((position) => position > -1)).toBe(true);
        expect([...positions].sort((a, b) => a - b)).toEqual(positions);
    });
});
