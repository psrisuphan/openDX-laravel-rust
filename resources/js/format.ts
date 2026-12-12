import type { Locale } from './i18n';

/**
 * Single source of truth for Intl BCP 47 locale tags.
 * Thai uses Gregorian (CE) years with Western digits (`th-TH-u-ca-gregory-nu-latn`) so displayed
 * dates align with ISO `YYYY-MM-DD` inputs and URLs; English uses `en-US`.
 */
export function intlLocale(locale: Locale = 'en'): string {
    return locale === 'th' ? 'th-TH-u-ca-gregory-nu-latn' : 'en-US';
}

const thbFormatters: Record<Locale, Intl.NumberFormat> = {
    en: new Intl.NumberFormat(intlLocale('en'), {
        style: 'currency',
        currency: 'THB',
        currencyDisplay: 'narrowSymbol',
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
    }),
    th: new Intl.NumberFormat(intlLocale('th'), {
        style: 'currency',
        currency: 'THB',
        currencyDisplay: 'narrowSymbol',
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
    }),
};

export function formatThb(amount: string, locale: Locale = 'en'): string {
    const parsed = Number(amount);
    if (Number.isNaN(parsed)) {
        return `฿${amount}`;
    }
    return thbFormatters[locale].format(parsed);
}

/**
 * Milliseconds since the epoch for a UTC calendar date and time. `Date.UTC` treats years 0–99 as
 * 1900–1999, so the full year is set explicitly to keep every stored year (search shows all dates).
 */
export function utcMillis(year: number, monthIndex: number, day: number, hours = 0, minutes = 0, seconds = 0): number {
    const date = new Date(0);
    date.setUTCFullYear(year, monthIndex, day);
    date.setUTCHours(hours, minutes, seconds, 0);
    return date.getTime();
}

export function formatDateHeading(localDate: string, locale: Locale = 'en'): string {
    const [year, month, day] = localDate.split('-').map(Number);
    if (!year || !month || !day) {
        return localDate;
    }
    const date = new Date(utcMillis(year, month - 1, day));
    return new Intl.DateTimeFormat(intlLocale(locale), {
        weekday: 'short',
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        timeZone: 'UTC',
    }).format(date);
}

export function formatDateShort(localDate: string, locale: Locale = 'en'): string {
    const [year, month, day] = localDate.split('-').map(Number);
    if (!year || !month || !day) {
        return localDate;
    }
    const date = new Date(utcMillis(year, month - 1, day));
    return new Intl.DateTimeFormat(intlLocale(locale), {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        timeZone: 'UTC',
    }).format(date);
}

export function formatDateTime(isoUtc: string, timezone: string, locale: Locale = 'en'): string {
    const date = new Date(isoUtc);
    if (Number.isNaN(date.getTime())) {
        return isoUtc;
    }
    return new Intl.DateTimeFormat(intlLocale(locale), {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
        timeZone: timezone,
    }).format(date);
}

export function formatTimeOnly(isoUtc: string, timezone: string, locale: Locale = 'en'): string {
    const date = new Date(isoUtc);
    if (Number.isNaN(date.getTime())) {
        return '';
    }
    return new Intl.DateTimeFormat(intlLocale(locale), {
        hour: '2-digit',
        minute: '2-digit',
        timeZone: timezone,
    }).format(date);
}

export function isoToDateTimeLocal(isoUtc: string, timezone: string): string {
    const date = new Date(isoUtc);
    if (Number.isNaN(date.getTime())) {
        return '';
    }
    const parts = new Intl.DateTimeFormat('en-CA', {
        timeZone: timezone,
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        hourCycle: 'h23',
    }).formatToParts(date);

    const get = (type: string) => parts.find((p) => p.type === type)?.value ?? '00';
    return `${get('year')}-${get('month')}-${get('day')}T${get('hour')}:${get('minute')}`;
}

export function isoToLocalDate(isoUtc: string, timezone: string): string {
    const localDateTime = isoToDateTimeLocal(isoUtc, timezone);
    return localDateTime ? localDateTime.slice(0, 10) : '';
}

export function todayLocalDate(timezone: string): string {
    return isoToLocalDate(new Date().toISOString(), timezone);
}

export function nowDateTimeLocal(timezone: string): string {
    return isoToDateTimeLocal(new Date().toISOString(), timezone);
}

export function dateTimeLocalToIso(localValue: string, timezone: string): string {
    const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec(localValue.trim());
    if (!match) {
        return localValue;
    }
    const [, y, m, d, hh, mm] = match;
    const naiveUtcMs = utcMillis(Number(y), Number(m) - 1, Number(d), Number(hh), Number(mm));
    // The offset at the naive instant can differ from the offset at the real instant near a DST
    // transition, so re-sample it at the first guess and correct once.
    const firstOffset = timezoneOffsetMinutes(new Date(naiveUtcMs), timezone);
    const firstGuessMs = naiveUtcMs - firstOffset * 60_000;
    const actualOffset = timezoneOffsetMinutes(new Date(firstGuessMs), timezone);
    const utcMs = actualOffset === firstOffset ? firstGuessMs : naiveUtcMs - actualOffset * 60_000;
    return new Date(utcMs).toISOString().replace(/\.\d{3}Z$/, 'Z');
}

function timezoneOffsetMinutes(date: Date, timezone: string): number {
    const parts = new Intl.DateTimeFormat('en-US', {
        timeZone: timezone,
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        hour: '2-digit',
        minute: '2-digit',
        second: '2-digit',
        hourCycle: 'h23',
    }).formatToParts(date);

    const get = (type: string) => Number(parts.find((p) => p.type === type)?.value ?? '0');
    const asUtc = utcMillis(get('year'), get('month') - 1, get('day'), get('hour'), get('minute'), get('second'));
    return Math.round((asUtc - date.getTime()) / 60_000);
}
