import { describe, expect, test } from 'vite-plus/test';

import { formatMoney } from './masks';

describe('formatMoney', () => {
    test('reads typed digits as centavos, right to left', () => {
        expect(formatMoney('5')).toBe('0,05');
        expect(formatMoney('50')).toBe('0,50');
        expect(formatMoney('500')).toBe('5,00');
        expect(formatMoney('500000')).toBe('5.000,00');
        expect(formatMoney('123456789')).toBe('1.234.567,89');
    });

    test('a deleted digit regroups the rest', () => {
        expect(formatMoney('5.000,0')).toBe('500,00');
        expect(formatMoney('1.500,000')).toBe('15.000,00');
    });

    test('emptying the digits empties the field', () => {
        expect(formatMoney('')).toBe('');
        expect(formatMoney('0,0')).toBe('');
        expect(formatMoney('R$ ')).toBe('');
    });

    test('pasted amounts keep only their digits, up to twelve', () => {
        expect(formatMoney('R$ 2.450,00')).toBe('2.450,00');
        expect(formatMoney('99999999999999')).toBe('9.999.999.999,99');
    });
});
