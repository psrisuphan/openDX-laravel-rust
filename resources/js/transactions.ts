import type { TransactionAttachment } from './attachments';
import { categoryLabel, type Category, type DefaultCategory } from './categories';
import {
    dateTimeLocalToIso,
    formatDateHeading,
    formatDateShort,
    formatDateTime,
    isoToDateTimeLocal,
    isoToLocalDate,
    nowDateTimeLocal,
    todayLocalDate,
} from './format';
import { translate, type Locale } from './i18n';
import { buildPeriodQueryParams, type PeriodQueryParams } from './reports';
import { unicodeCharCount } from './tags';

export const MIN_SEARCH_CHARS = 3;
export const MAX_SEARCH_CHARS = 100;

export const TRANSACTIONS_RELOAD_PROPS = [
    'transactions',
    'pendingTransactions',
    'totals',
    'filters',
    'searchQuery',
    'isSearching',
    'activeTag',
    'filterError',
    'searchError',
    'tagError',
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
    payment_method: string | null;
    tags: string[];
    spent_at: string | null;
    due_at: string | null;
    effective_at: string;
    local_date: string;
    day_total: string;
    is_auto_paid: boolean;
    recurring_rule_id: string | null;
    has_attachment: boolean;
}

export interface PendingTransactionItem extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    payment_method: string | null;
    tags: string[];
    due_at: string;
    due_local_date: string;
    recurring_rule_id: string | null;
    occurrence_date: string | null;
    has_attachment: boolean;
}

export interface TransactionDetail extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    note: string | null;
    payment_method: string | null;
    tags: string[];
    spent_at: string | null;
    due_at: string | null;
    effective_at: string;
    is_pending: boolean;
    is_auto_paid: boolean;
    can_confirm_payment: boolean;
    can_unconfirm_payment: boolean;
    recurring_rule_id: string | null;
    occurrence_date: string | null;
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
    is_pending: boolean;
    spent_at_local: string;
    due_date: string;
    note: string;
    payment_method: string;
    tags: string[];
    attachment: File | null;
    remove_attachment: boolean;
}

export function transactionCategoryLabel(
    item: TransactionCategoryRef,
    defaults: DefaultCategory[],
    locale: Locale,
): string {
    return categoryLabel({ key: item.category_key, name: item.category_name }, defaults, locale);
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

export function isValidSearchTerm(raw: string): boolean {
    const length = unicodeCharCount(raw.trim());
    return length >= MIN_SEARCH_CHARS && length <= MAX_SEARCH_CHARS;
}

export function searchValidationHint(raw: string, locale: Locale): string | null {
    const trimmed = raw.trim();
    const length = unicodeCharCount(trimmed);
    if (length === 0) {
        return null;
    }
    if (length < MIN_SEARCH_CHARS) {
        return translate(locale, 'validation.search.tooShort', { min: MIN_SEARCH_CHARS });
    }
    if (length > MAX_SEARCH_CHARS) {
        return translate(locale, 'validation.search.tooLong', { max: MAX_SEARCH_CHARS });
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

/**
 * Resolves the search term to send when toggling or clearing a tag filter so an in-flight typed
 * search (valid 3–100 chars) is included in the same reload instead of triggering a second
 * debounced reload 300 ms later.
 */
export function effectiveSearchForTagAction(queryText: string, searchQuery: string, isSearching: boolean): string {
    const trimmed = queryText.trim();
    if (trimmed.length === 0) {
        return '';
    }
    if (isValidSearchTerm(trimmed)) {
        return trimmed;
    }
    return isSearching ? searchQuery : '';
}

export function dayTotalLabel(isSearching: boolean, activeTag: string | null): string {
    return isSearching || activeTag !== null ? 'Matching day total' : 'Day total';
}

export function buildTransactionsReloadParams(
    period: PeriodQueryParams,
    rawSearch: string,
    activeTag: string | null,
): Record<string, string | undefined> {
    const trimmed = rawSearch.trim();
    const trimmedTag = activeTag?.trim() ?? '';
    return {
        ...buildPeriodQueryParams(period),
        q: trimmed.length > 0 ? trimmed : undefined,
        tag: trimmedTag.length > 0 ? trimmedTag : undefined,
        cursor: undefined,
    };
}

/**
 * Builds the `/transactions` link for a tag on SCR-06, preserving the transaction's local month so
 * clicking a tag on an older expense does not land on an empty current month (FR-RP-07).
 */
export function tagFilterHref(tag: string, spentAt: string, timezone: string): string {
    const params = new URLSearchParams();
    const localDate = isoToLocalDate(spentAt, timezone);
    if (localDate) {
        params.set('period', 'month');
        params.set('date', localDate);
    }
    params.set('tag', tag);
    return `/transactions?${params.toString()}`;
}

export function transactionsCountLabel(count: number, isFiltered: boolean): string {
    const noun = count === 1 ? 'expense' : 'expenses';
    return isFiltered ? `${count} matching ${noun}` : `${count} ${noun}`;
}

export function transactionsSummaryHeading(
    isSearching: boolean,
    searchQuery: string,
    activeTag: string | null,
    periodLabel: string,
): string {
    if (isSearching && activeTag) {
        return `Matching expenses across all dates for "${searchQuery}" with tag #${activeTag}`;
    }
    if (isSearching) {
        return `Matching expenses across all dates for "${searchQuery}"`;
    }
    if (activeTag) {
        return `Paid total (${periodLabel}) · Tag #${activeTag}`;
    }
    return `Paid total (${periodLabel})`;
}

export function transactionsSummarySubtext(count: number, isSearching: boolean, activeTag: string | null): string {
    const isFiltered = isSearching || activeTag !== null;
    const base = transactionsCountLabel(count, isFiltered);
    return isFiltered ? `${base} · Daily headers show matching totals for each day` : base;
}

export function transactionsEmptyMessage(
    isSearching: boolean,
    searchQuery: string,
    activeTag: string | null,
    periodLabel: string,
): string {
    if (isSearching && activeTag) {
        return `No expenses matched "${searchQuery}" with tag #${activeTag}.`;
    }
    if (isSearching) {
        return `No expenses matched "${searchQuery}".`;
    }
    if (activeTag) {
        return `No paid expenses tagged #${activeTag} in ${periodLabel}.`;
    }
    return `No paid expenses recorded in ${periodLabel}.`;
}

export function pendingSectionHeading(isSearching: boolean, activeTag: string | null): string {
    if (isSearching && activeTag) {
        return `Pending (matching search · #${activeTag})`;
    }
    if (isSearching) {
        return 'Pending (matching search across all dates)';
    }
    if (activeTag) {
        return `Pending (#${activeTag})`;
    }
    return 'Pending';
}

export function pendingToggleLabel(visible: boolean, count: number): string {
    return visible ? `Hide pending (${count})` : `Show pending (${count})`;
}

export function transactionStatusLabel(detail: Pick<TransactionDetail, 'is_pending' | 'is_auto_paid'>): string {
    if (detail.is_pending) {
        return 'Pending';
    }
    if (detail.is_auto_paid) {
        return 'Paid (auto)';
    }
    return 'Paid';
}

export function transactionStatusBadgeClass(isPending: boolean): string {
    return isPending ? 'badge-pending' : 'badge-auto';
}

export function transactionEditButtonClass(canConfirmPayment: boolean): string {
    return canConfirmPayment ? 'btn' : 'btn-primary';
}

export function pendingDueDate(
    item: Pick<PendingTransactionItem, 'occurrence_date' | 'due_local_date'>,
    locale: Locale,
): string {
    return formatDateShort(item.occurrence_date ?? item.due_local_date, locale);
}

export function transactionPrimaryTimeLabel(detail: Pick<TransactionDetail, 'is_pending' | 'is_auto_paid'>): string {
    if (detail.is_pending) {
        return 'Due at';
    }
    if (detail.is_auto_paid) {
        return 'Paid automatically at';
    }
    return 'Spent at';
}

export function transactionPrimaryTimeValue(
    detail: Pick<TransactionDetail, 'is_pending' | 'occurrence_date' | 'effective_at'>,
    timezone: string,
    locale: Locale,
): string {
    if (detail.is_pending && detail.occurrence_date) {
        return formatDateHeading(detail.occurrence_date, locale);
    }
    return formatDateTime(detail.effective_at, timezone, locale);
}

export function transactionOriginalDueValue(
    detail: Pick<TransactionDetail, 'occurrence_date' | 'due_at'>,
    timezone: string,
    locale: Locale,
): string {
    if (detail.occurrence_date) {
        return formatDateHeading(detail.occurrence_date, locale);
    }
    return detail.due_at ? formatDateTime(detail.due_at, timezone, locale) : '';
}

export function buildTransactionFormState(
    transaction: TransactionDetail | null,
    categories: Category[],
    timezone: string,
): TransactionFormState {
    const today = todayLocalDate(timezone);
    if (transaction) {
        const dueDate = transaction.due_at ? isoToLocalDate(transaction.due_at, timezone) : today;
        return {
            version: transaction.version,
            title: transaction.title,
            amount: transaction.amount,
            category_id: transaction.category_id,
            is_pending: transaction.is_pending,
            spent_at_local: transaction.is_pending ? '' : isoToDateTimeLocal(transaction.effective_at, timezone),
            due_date: dueDate || today,
            note: transaction.note ?? '',
            payment_method: transaction.payment_method ?? '',
            tags: [...transaction.tags],
            attachment: null,
            remove_attachment: false,
        };
    }

    return {
        version: '',
        title: '',
        amount: '',
        category_id: categories[0]?.id ?? '',
        is_pending: false,
        spent_at_local: nowDateTimeLocal(timezone),
        due_date: today,
        note: '',
        payment_method: '',
        tags: [],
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
    is_pending: boolean;
    spent_at: string;
    due_date: string;
    note: string;
    payment_method: string;
    tags: string[];
    remove_attachment: boolean;
    attachment?: File;
}

/**
 * Builds the request body.
 * - Pending items send `is_pending: true` + `due_date` (no `spent_at`).
 * - Auto-paid items (`is_auto_paid: true`) send `spent_at: ''` when the datetime-local input was
 *   untouched so the server keeps `spent_at = NULL` and preserves notification visibility (BR-12).
 * - Other edited Paid items keep the original `spent_at` seconds when untouched.
 * - `attachment` is omitted when null so edits without a new file stay JSON rather than FormData.
 */
export function buildTransactionPayload(
    data: TransactionFormState,
    initial: TransactionFormState,
    transaction: TransactionDetail | null,
    timezone: string,
    tagsOverride?: string[],
): TransactionPayload {
    const spentAtUnchanged = transaction !== null && data.spent_at_local === initial.spent_at_local;
    let spentAt = '';
    if (!data.is_pending) {
        if (spentAtUnchanged && transaction.is_auto_paid) {
            spentAt = '';
        } else if (spentAtUnchanged) {
            spentAt = transaction.spent_at ?? transaction.effective_at;
        } else {
            spentAt = dateTimeLocalToIso(data.spent_at_local, timezone);
        }
    }

    const payload: TransactionPayload = {
        version: data.version,
        title: data.title,
        amount: data.amount,
        category_id: data.category_id,
        is_pending: data.is_pending,
        spent_at: spentAt,
        due_date: data.is_pending ? data.due_date : '',
        note: data.note,
        payment_method: data.payment_method,
        tags: tagsOverride ?? data.tags,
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
