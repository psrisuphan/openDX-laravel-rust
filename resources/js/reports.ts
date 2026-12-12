export type PeriodKind = 'day' | 'week' | 'month' | 'custom';

export interface PeriodFilters {
    period: PeriodKind;
    date: string;
    start_date: string;
    end_date: string;
    prev_date: string | null;
    next_date: string | null;
}

export interface PeriodTotals {
    paid_total: string;
    paid_count: number;
    pending_total: string;
    pending_count: number;
}

export interface PeriodQueryParams {
    period: PeriodKind;
    date?: string;
    from?: string;
    to?: string;
}

export const PERIOD_OPTIONS: Array<{ value: PeriodKind; label: string }> = [
    { value: 'day', label: 'Day' },
    { value: 'week', label: 'Week' },
    { value: 'month', label: 'Month' },
    { value: 'custom', label: 'Custom' },
];

export function buildPeriodQueryParams(selection: PeriodQueryParams): Record<string, string | undefined> {
    if (selection.period === 'custom') {
        return {
            period: 'custom',
            date: undefined,
            from: selection.from || undefined,
            to: selection.to || undefined,
        };
    }

    return {
        period: selection.period,
        date: selection.date || undefined,
        from: undefined,
        to: undefined,
    };
}

export function periodSelectionFromFilters(filters: PeriodFilters): PeriodQueryParams {
    if (filters.period === 'custom') {
        return {
            period: 'custom',
            from: filters.start_date,
            to: filters.end_date,
        };
    }
    return {
        period: filters.period,
        date: filters.date,
    };
}

export function buildPeriodHref(basePath: string, filters: PeriodFilters): string {
    const params = new URLSearchParams();
    params.set('period', filters.period);
    if (filters.period === 'custom') {
        params.set('from', filters.start_date);
        params.set('to', filters.end_date);
    } else {
        params.set('date', filters.date);
    }
    return `${basePath}?${params.toString()}`;
}

export function validateCustomRange(from: string, to: string): string | null {
    if (!from.trim() || !to.trim()) {
        return 'Choose both start and end dates.';
    }
    if (from > to) {
        return 'Start date must be on or before end date.';
    }
    return null;
}

function parseUtcDate(localDate: string): Date | null {
    const [year, month, day] = localDate.split('-').map(Number);
    if (!year || !month || !day) {
        return null;
    }
    return new Date(Date.UTC(year, month - 1, day));
}

export function formatPeriodRangeLabel(filters: PeriodFilters): string {
    const start = parseUtcDate(filters.start_date);
    const end = parseUtcDate(filters.end_date);
    if (!start || !end) {
        return `${filters.start_date} – ${filters.end_date}`;
    }

    if (filters.period === 'month') {
        return new Intl.DateTimeFormat(undefined, {
            year: 'numeric',
            month: 'long',
            timeZone: 'UTC',
        }).format(start);
    }

    if (filters.period === 'day' || filters.start_date === filters.end_date) {
        return new Intl.DateTimeFormat(undefined, {
            weekday: 'short',
            year: 'numeric',
            month: 'short',
            day: 'numeric',
            timeZone: 'UTC',
        }).format(start);
    }

    const fmt = new Intl.DateTimeFormat(undefined, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        timeZone: 'UTC',
    });
    return `${fmt.format(start)} – ${fmt.format(end)}`;
}
