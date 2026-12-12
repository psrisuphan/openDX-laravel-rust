import type { Category } from './categories';
import { formatDateShort, todayLocalDate } from './format';
import type { Locale } from './i18n';
import type { TransactionCategoryRef } from './transactions';

export type FrequencyUnit = 'day' | 'week' | 'month' | 'year';

export interface FrequencyOption {
    value: FrequencyUnit;
    label: string;
}

export const FREQUENCY_UNITS: FrequencyOption[] = [
    { value: 'day', label: 'Day(s)' },
    { value: 'week', label: 'Week(s)' },
    { value: 'month', label: 'Month(s)' },
    { value: 'year', label: 'Year(s)' },
];

export interface RecurringRuleItem extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    payment_method: string | null;
    tags: string[];
    frequency_unit: FrequencyUnit;
    frequency_interval: number;
    start_date: string;
    end_date: string | null;
    generated_until: string | null;
    created_at: string;
    updated_at: string;
    version: string;
}

export interface RecurringRuleFormState {
    version: string;
    title: string;
    amount: string;
    category_id: string;
    frequency_unit: FrequencyUnit;
    frequency_interval: string;
    start_date: string;
    end_date: string;
    note: string;
    payment_method: string;
    tags: string[];
}

export interface RecurringRulePayload {
    version: string;
    title: string;
    amount: string;
    category_id: string;
    frequency_unit: FrequencyUnit;
    frequency_interval: string;
    start_date: string;
    end_date: string;
    note: string;
    payment_method: string;
    tags: string[];
}

export function formatFrequency(unit: string, interval: number): string {
    const plural = interval === 1 ? '' : 's';
    const base = unit === 'day' || unit === 'week' || unit === 'month' || unit === 'year' ? unit : 'month';
    return interval === 1 ? `Every ${base}` : `Every ${interval} ${base}${plural}`;
}

export function formatScheduleSummary(
    rule: Pick<RecurringRuleItem, 'start_date' | 'end_date'>,
    locale: Locale = 'en',
): string {
    const start = formatDateShort(rule.start_date, locale);
    return rule.end_date
        ? `Starts ${start} · Ends ${formatDateShort(rule.end_date, locale)}`
        : `Starts ${start} · No end date`;
}

export function buildRecurringFormState(
    rule: RecurringRuleItem | null,
    categories: Category[],
    timezone: string,
): RecurringRuleFormState {
    if (rule) {
        return {
            version: rule.version,
            title: rule.title,
            amount: rule.amount,
            category_id: rule.category_id,
            frequency_unit: rule.frequency_unit,
            frequency_interval: String(rule.frequency_interval),
            start_date: rule.start_date,
            end_date: rule.end_date ?? '',
            note: rule.note ?? '',
            payment_method: rule.payment_method ?? '',
            tags: [...rule.tags],
        };
    }

    return {
        version: '',
        title: '',
        amount: '',
        category_id: categories[0]?.id ?? '',
        frequency_unit: 'month',
        frequency_interval: '1',
        start_date: todayLocalDate(timezone),
        end_date: '',
        note: '',
        payment_method: '',
        tags: [],
    };
}

export function buildRecurringPayload(data: RecurringRuleFormState, tagsOverride?: string[]): RecurringRulePayload {
    return {
        version: data.version,
        title: data.title,
        amount: data.amount,
        category_id: data.category_id,
        frequency_unit: data.frequency_unit,
        frequency_interval: data.frequency_interval,
        start_date: data.start_date,
        end_date: data.end_date,
        note: data.note,
        payment_method: data.payment_method,
        tags: tagsOverride ?? data.tags,
    };
}

export function canSubmitRecurringForm(
    processing: boolean,
    noSelectableCategories: boolean,
    hasClientError: boolean,
): boolean {
    return !processing && !noSelectableCategories && !hasClientError;
}

export interface DeleteRuleDialogCopy {
    title: string;
    message: string;
    confirmLabel: string;
}

export function deleteRuleDialogCopy(rule: RecurringRuleItem | null): DeleteRuleDialogCopy {
    return {
        title: 'Delete recurring rule?',
        message: rule
            ? `Delete "${rule.title}" permanently? All future pending occurrences will be removed immediately (skipping Trash), while already-paid expenses will remain intact.`
            : '',
        confirmLabel: 'Delete rule',
    };
}
