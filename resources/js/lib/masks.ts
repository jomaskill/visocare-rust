/** Input masks matching the Alpine `x-mask` patterns the Livewire forms use. */

function digits(value: string, limit: number) {
    return value.replace(/\D/g, '').slice(0, limit);
}

/** `999.999.999-99` */
export function formatCpf(value: string) {
    return digits(value, 11)
        .replace(/^(\d{3})(\d)/, '$1.$2')
        .replace(/^(\d{3})\.(\d{3})(\d)/, '$1.$2.$3')
        .replace(/^(\d{3})\.(\d{3})\.(\d{3})(\d)/, '$1.$2.$3-$4');
}

/** `99999-999` */
export function formatCep(value: string) {
    return digits(value, 8).replace(/^(\d{5})(\d)/, '$1-$2');
}

/** `(99) 9999-9999`, or `(99) 99999-9999` once an eleventh digit is typed. */
export function formatPhone(value: string) {
    const number = digits(value, 11);

    if (number.length <= 2) {
        return number.length ? `(${number}` : '';
    }

    const local = number.slice(2);
    const split = number.length > 10 ? 5 : 4;
    const head = local.slice(0, split);
    const tail = local.slice(split);

    return `(${number.slice(0, 2)}) ${head}${tail ? `-${tail}` : ''}`;
}

/**
 * Right-to-left currency, like a card terminal: digits fill in from the
 * centavos, so `5`, `50`, `500`, `5000` read `0,05`, `0,50`, `5,00`, `50,00`.
 * Leading zeros drop, so backspacing through `0,01` empties the field.
 */
export function formatMoney(value: string) {
    const typed = value.replace(/\D/g, '').replace(/^0+/, '').slice(0, 12);

    if (typed === '') {
        return '';
    }

    const padded = typed.padStart(3, '0');
    const reais = padded.slice(0, -2).replace(/^0+(?=\d)/, '');

    return `${reais.replace(/\B(?=(\d{3})+(?!\d))/g, '.')},${padded.slice(-2)}`;
}
