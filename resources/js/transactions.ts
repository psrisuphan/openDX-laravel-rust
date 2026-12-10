import { categoryLabel, type Category, type DefaultCategory } from './categories';
import { dateTimeLocalToIso, isoToDateTimeLocal, nowDateTimeLocal } from './format';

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
}

export interface DailyTotal {
    local_date: string;
    total: string;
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
}

export function transactionCategoryLabel(item: TransactionCategoryRef, defaults: DefaultCategory[]): string {
    return categoryLabel({ key: item.category_key, name: item.category_name }, defaults);
}

export function groupTransactionsByDay(
    transactions: TransactionListItem[],
    dailyTotals: DailyTotal[],
): TransactionDayGroup[] {
    const totalsByDate = new Map(dailyTotals.map((entry) => [entry.local_date, entry.total]));
    const groups: TransactionDayGroup[] = [];

    for (const item of transactions) {
        const current = groups.at(-1);
        if (current && current.localDate === item.local_date) {
            current.items.push(item);
        } else {
            groups.push({
                localDate: item.local_date,
                total: totalsByDate.get(item.local_date) ?? item.amount,
                items: [item],
            });
        }
    }

    return groups;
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
        };
    }

    return {
        version: '',
        title: '',
        amount: '',
        category_id: categories[0]?.id ?? '',
        spent_at_local: nowDateTimeLocal(timezone),
        note: '',
    };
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
}

/**
 * Builds the request body. The datetime-local input has minute precision, so when the user did not
 * touch it while editing, the original `spent_at` is sent back to keep its seconds.
 */
export function buildTransactionPayload(
    data: TransactionFormState,
    initial: TransactionFormState,
    transaction: TransactionDetail | null,
    timezone: string,
): TransactionPayload {
    const spentAtUnchanged = transaction !== null && data.spent_at_local === initial.spent_at_local;
    return {
        version: data.version,
        title: data.title,
        amount: data.amount,
        category_id: data.category_id,
        spent_at: spentAtUnchanged ? transaction.spent_at : dateTimeLocalToIso(data.spent_at_local, timezone),
        note: data.note,
    };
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
            message: `Permanently delete all ${itemCount} item(s) in Trash? This action cannot be undone.`,
            confirmLabel: 'Empty Trash',
        };
    }
    return {
        title: 'Delete expense permanently?',
        message: action ? `Permanently delete "${action.item.title}"? This action cannot be undone.` : '',
        confirmLabel: 'Delete permanently',
    };
}

export function trashActionUrl(action: Exclude<TrashPendingAction, null>): string {
    return action.kind === 'empty' ? '/trash' : `/trash/${action.item.id}`;
}
