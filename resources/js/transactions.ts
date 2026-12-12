import type { TransactionAttachment } from './attachments';
import { categoryLabel, type Category, type DefaultCategory } from './categories';
import { dateTimeLocalToIso, isoToDateTimeLocal, nowDateTimeLocal } from './format';
import { buildPeriodQueryParams, type PeriodQueryParams } from './reports';

export const MIN_SEARCH_CHARS = 3;
export const MAX_SEARCH_CHARS = 100;

export const TRANSACTIONS_RELOAD_PROPS = [
    'transactions',
    'totals',
    'filters',
    'searchQuery',
    'isSearching',
    'filterError',
    'searchError',
];

export interface CursorPaginator<T> {
    data: T[];
    path: string;
    per_page: number;
    next_cursor: string | null;
    next_page_url: string | null;
    prev_cursor: string | null;
    prev_page_url: string | null;
}

export interface TransactionCategoryRef {
    category_id: string;
    category_key: string | null;
    category_name: string | null;
    category_icon: string;
    category_color: string;
    category_is_hidden: boolean;
}

export interface TransactionListItem extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    spent_at: string;
    effective_at: string;
    local_date: string;
    day_total: string;
    has_attachment: boolean;
}

export interface TransactionDetail extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    spent_at: string;
    effective_at: string;
    created_at: string;
    updated_at: string;
    version: string;
    attachment: TransactionAttachment | null;
}

export interface TrashItem extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    effective_at: string;
    deleted_at: string;
    days_remaining: number;
}

export interface TransactionDayGroup {
    localDate: string;
    total: string;
    items: TransactionListItem[];
}

export interface TransactionFormState {
    version: string;
    title: string;
    amount: string;
    category_id: string;
    spent_at_local: string;
    note: string;
    attachment: File | null;
    remove_attachment: boolean;
}

export function transactionCategoryLabel(item: TransactionCategoryRef, defaults: DefaultCategory[]): string {
    return categoryLabel({ key: item.category_key, name: item.category_name }, defaults);
}

export function groupTransactionsByDay(transactions: TransactionListItem[]): TransactionDayGroup[] {
    const groups: TransactionDayGroup[] = [];

    for (const item of transactions) {
        const current = groups.at(-1);
        if (current && current.localDate === item.local_date) {
            current.items.push(item);
        } else {
            groups.push({
                localDate: item.local_date,
                total: item.day_total,
                items: [item],
            });
        }
    }

    return groups;
}

function unicodeCharCount(value: string): number {
    return Array.from(value).length;
}

export function searchValidationHint(raw: string): string | null {
    const trimmed = raw.trim();
    const length = unicodeCharCount(trimmed);
    if (length === 0) {
        return null;
    }
    if (length < MIN_SEARCH_CHARS) {
        return `Enter at least ${MIN_SEARCH_CHARS} characters to search.`;
    }
    if (length > MAX_SEARCH_CHARS) {
        return `Enter a search term up to ${MAX_SEARCH_CHARS} characters.`;
    }
    return null;
}

export function shouldAutoReloadSearch(raw: string, currentServerQuery: string, isSearching: boolean): boolean {
    const trimmed = raw.trim();
    if (trimmed === currentServerQuery) {
        return false;
    }
    const length = unicodeCharCount(trimmed);
    if (length === 0) {
        return isSearching || currentServerQuery.length > 0;
    }
    return length >= MIN_SEARCH_CHARS && length <= MAX_SEARCH_CHARS;
}

/** The Clear button shows while there is text in the box or a search is applied. */
export function canClearSearch(queryText: string, isSearching: boolean): boolean {
    return queryText.length > 0 || isSearching;
}

/** Clearing reloads only when the server still holds a search term or a search error to drop. */
export function shouldReloadOnClear(isSearching: boolean, searchQuery: string, searchError: string | null): boolean {
    return isSearching || searchQuery.length > 0 || searchError !== null;
}

export function dayTotalLabel(isSearching: boolean): string {
    return isSearching ? 'Matching day total' : 'Day total';
}

export function buildTransactionsReloadParams(
    period: PeriodQueryParams,
    rawSearch: string,
): Record<string, string | undefined> {
    const trimmed = rawSearch.trim();
    return {
        ...buildPeriodQueryParams(period),
        q: trimmed.length > 0 ? trimmed : undefined,
        cursor: undefined,
    };
}

export function transactionsCountLabel(count: number, isSearching: boolean): string {
    const noun = count === 1 ? 'expense' : 'expenses';
    return isSearching ? `${count} matching ${noun}` : `${count} ${noun}`;
}

export function transactionsSummaryHeading(isSearching: boolean, searchQuery: string, periodLabel: string): string {
    return isSearching ? `Matching expenses across all dates for "${searchQuery}"` : `Paid total (${periodLabel})`;
}

export function transactionsSummarySubtext(count: number, isSearching: boolean): string {
    const base = transactionsCountLabel(count, isSearching);
    return isSearching ? `${base} · Daily headers show matching totals for each day` : base;
}

export function transactionsEmptyMessage(isSearching: boolean, searchQuery: string, periodLabel: string): string {
    return isSearching ? `No expenses matched "${searchQuery}".` : `No paid expenses recorded in ${periodLabel}.`;
}

export function buildTransactionFormState(
    transaction: TransactionDetail | null,
    categories: Category[],
    timezone: string,
): TransactionFormState {
    if (transaction) {
        return {
            version: transaction.version,
            title: transaction.title,
            amount: transaction.amount,
            category_id: transaction.category_id,
            spent_at_local: isoToDateTimeLocal(transaction.spent_at, timezone),
            note: transaction.note ?? '',
            attachment: null,
            remove_attachment: false,
        };
    }

    return {
        version: '',
        title: '',
        amount: '',
        category_id: categories[0]?.id ?? '',
        spent_at_local: nowDateTimeLocal(timezone),
        note: '',
        attachment: null,
        remove_attachment: false,
    };
}

export function canSubmitTransactionForm(
    processing: boolean,
    noSelectableCategories: boolean,
    attachmentCompressing: boolean,
    hasAttachmentClientError: boolean,
): boolean {
    return !processing && !noSelectableCategories && !attachmentCompressing && !hasAttachmentClientError;
}

export function daysRemainingLabel(days: number): string {
    return days === 1 ? '1 day left' : `${days} days left`;
}

export interface TransactionPayload {
    version: string;
    title: string;
    amount: string;
    category_id: string;
    spent_at: string;
    note: string;
    remove_attachment: boolean;
    attachment?: File;
}

/**
 * Builds the request body. The datetime-local input has minute precision, so when the user did not
 * touch it while editing, the original `spent_at` is sent back to keep its seconds.
 * `attachment` is omitted when null so edits without a new file stay JSON rather than FormData.
 */
export function buildTransactionPayload(
    data: TransactionFormState,
    initial: TransactionFormState,
    transaction: TransactionDetail | null,
    timezone: string,
): TransactionPayload {
    const spentAtUnchanged = transaction !== null && data.spent_at_local === initial.spent_at_local;
    const payload: TransactionPayload = {
        version: data.version,
        title: data.title,
        amount: data.amount,
        category_id: data.category_id,
        spent_at: spentAtUnchanged ? transaction.spent_at : dateTimeLocalToIso(data.spent_at_local, timezone),
        note: data.note,
        remove_attachment: data.attachment === null && data.remove_attachment,
    };
    if (data.attachment !== null) {
        payload.attachment = data.attachment;
    }
    return payload;
}

export type TrashPendingAction = { kind: 'single'; item: TrashItem } | { kind: 'empty' } | null;

export interface TrashDialogCopy {
    title: string;
    message: string;
    confirmLabel: string;
}

export function trashDialogCopy(action: TrashPendingAction, itemCount: number): TrashDialogCopy {
    if (action?.kind === 'empty') {
        return {
            title: 'Empty Trash?',
            message: `Permanently delete all ${itemCount} item(s) and any attached receipts in Trash? This action cannot be undone.`,
            confirmLabel: 'Empty Trash',
        };
    }
    return {
        title: 'Delete expense permanently?',
        message: action
            ? `Permanently delete "${action.item.title}" and any attached receipt? This action cannot be undone.`
            : '',
        confirmLabel: 'Delete permanently',
    };
}

export function trashActionUrl(action: Exclude<TrashPendingAction, null>): string {
    return action.kind === 'empty' ? '/trash' : `/trash/${action.item.id}`;
}
