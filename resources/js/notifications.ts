import { formatDateTime } from './format';
import type { Locale } from './i18n';
import type { TransactionCategoryRef } from './transactions';

export interface NotificationItem extends TransactionCategoryRef {
    id: string;
    title: string;
    amount: string;
    due_at: string;
    is_unread: boolean;
}

export function notificationsBadgeLabel(count: number | null | undefined): string | null {
    if (!count || count <= 0) {
        return null;
    }
    return count > 99 ? '99+' : String(count);
}

export function notificationAutoPaidLabel(dueAt: string, timezone: string, locale: Locale = 'en'): string {
    return `Paid automatically on ${formatDateTime(dueAt, timezone, locale)}`;
}
