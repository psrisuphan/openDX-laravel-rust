import { categoryColorHex, categoryLabel, type DefaultCategory } from './categories';
import { intlLocale, utcMillis } from './format';
import { translate, type Locale } from './i18n';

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

export function validateCustomRange(from: string, to: string, locale: Locale = 'en'): string | null {
    if (!from.trim() || !to.trim()) {
        return translate(locale, 'validation.period.missingBounds');
    }
    if (from > to) {
        return translate(locale, 'validation.period.invalidOrder');
    }
    return null;
}

function parseUtcDate(localDate: string): Date | null {
    const [year, month, day] = localDate.split('-').map(Number);
    if (!year || !month || !day) {
        return null;
    }
    return new Date(utcMillis(year, month - 1, day));
}

export function formatPeriodRangeLabel(filters: PeriodFilters, locale: Locale = 'en'): string {
    const start = parseUtcDate(filters.start_date);
    const end = parseUtcDate(filters.end_date);
    if (!start || !end) {
        return `${filters.start_date} – ${filters.end_date}`;
    }

    const tag = intlLocale(locale);

    if (filters.period === 'month') {
        return new Intl.DateTimeFormat(tag, {
            year: 'numeric',
            month: 'long',
            timeZone: 'UTC',
        }).format(start);
    }

    if (filters.period === 'day' || filters.start_date === filters.end_date) {
        return new Intl.DateTimeFormat(tag, {
            weekday: 'short',
            year: 'numeric',
            month: 'short',
            day: 'numeric',
            timeZone: 'UTC',
        }).format(start);
    }

    const fmt = new Intl.DateTimeFormat(tag, {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        timeZone: 'UTC',
    });
    return `${fmt.format(start)} – ${fmt.format(end)}`;
}

export interface CategoryBreakdownItem {
    category_id: string;
    category_key: string | null;
    category_name: string | null;
    category_icon: string;
    category_color: string;
    category_is_hidden: boolean;
    total: string;
    transaction_count: number;
}

export interface PieSlice {
    categoryId: string;
    label: string;
    isHidden: boolean;
    colorHex: string;
    total: string;
    transactionCount: number;
    percentageLabel: string;
    isFullCircle: boolean;
    pathData: string;
}

const PIE_CENTER = 100;
const PIE_RADIUS = 90;

function polarToCartesian(angleDegrees: number): { x: number; y: number } {
    const radians = ((angleDegrees - 90) * Math.PI) / 180;
    return {
        x: PIE_CENTER + PIE_RADIUS * Math.cos(radians),
        y: PIE_CENTER + PIE_RADIUS * Math.sin(radians),
    };
}

function sliceArcPath(startAngle: number, endAngle: number): string {
    const start = polarToCartesian(startAngle);
    const end = polarToCartesian(endAngle);
    const largeArc = endAngle - startAngle > 180 ? 1 : 0;
    return [
        `M ${PIE_CENTER} ${PIE_CENTER}`,
        `L ${start.x.toFixed(3)} ${start.y.toFixed(3)}`,
        `A ${PIE_RADIUS} ${PIE_RADIUS} 0 ${largeArc} 1 ${end.x.toFixed(3)} ${end.y.toFixed(3)}`,
        'Z',
    ].join(' ');
}

/** Converts category spending breakdown into SVG pie geometry and labels (FR-RP-04, FR-CA-06). */
export function computePieSlices(
    items: CategoryBreakdownItem[],
    defaults: DefaultCategory[],
    locale: Locale = 'en',
): PieSlice[] {
    const amounts = items.map((item) => Math.max(0, Number(item.total) || 0));
    const grandTotal = amounts.reduce((sum, value) => sum + value, 0);
    if (grandTotal <= 0) {
        return [];
    }

    let currentAngle = 0;
    const activeCount = amounts.filter((value) => value > 0).length;

    return items
        .map((item, index) => {
            const amount = amounts[index];
            if (amount <= 0) {
                return null;
            }
            const ratio = amount / grandTotal;
            const sweep = ratio * 360;
            const startAngle = currentAngle;
            const endAngle = currentAngle + sweep;
            currentAngle = endAngle;
            const isFullCircle = activeCount === 1 || sweep >= 359.999;

            return {
                categoryId: item.category_id,
                label: categoryLabel({ key: item.category_key, name: item.category_name }, defaults, locale),
                isHidden: item.category_is_hidden,
                colorHex: categoryColorHex(item.category_color),
                total: item.total,
                transactionCount: item.transaction_count,
                percentageLabel: `${(ratio * 100).toFixed(1)}%`,
                isFullCircle,
                pathData: isFullCircle ? '' : sliceArcPath(startAngle, endAngle),
            };
        })
        .filter((slice): slice is PieSlice => slice !== null);
}

export function summaryCountLabel(count: number): string {
    return count === 1 ? '1 expense' : `${count} expenses`;
}

export function pieChartAriaLabel(slices: PieSlice[]): string {
    const details = slices.map((slice) => `${slice.label}: ${slice.percentageLabel}`).join(', ');
    return `Spending by category: ${details}`;
}
