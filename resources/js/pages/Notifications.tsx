import { Link } from '@inertiajs/react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { Workspace } from '../components/Workspace';
import { formatThb } from '../format';
import { useI18n } from '../i18n';
import { notificationAutoPaidLabel, type NotificationItem } from '../notifications';

interface Props {
    timezone: string;
    notifications: NotificationItem[];
    defaults: DefaultCategory[];
}

export default function Notifications({ timezone, notifications, defaults }: Props) {
    const { locale } = useI18n();
    return (
        <Workspace title="Notifications">
            <p className="muted-text mb-6">
                Pending expenses that became Paid automatically in the last 7 days ({timezone}).
            </p>

            {notifications.length === 0 ? (
                <div className="card">
                    <p className="muted-text">No automatic payments in the last 7 days.</p>
                </div>
            ) : (
                <ul className="card">
                    {notifications.map((item) => (
                        <li key={item.id} className="list-row first:border-t-0 first:pt-0 last:pb-0">
                            <Link
                                href={`/transactions/${item.id}`}
                                className="flex min-h-11 items-center justify-between gap-4 py-1"
                            >
                                <div className="min-w-0 space-y-1">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <p className="truncate font-medium">{item.title}</p>
                                        {item.is_unread && <span className="badge-pending">New</span>}
                                    </div>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <CategoryBadge item={item} defaults={defaults} />
                                        <span className="muted-text">
                                            {notificationAutoPaidLabel(item.due_at, timezone, locale)}
                                        </span>
                                    </div>
                                </div>
                                <span className="shrink-0 font-semibold tabular-nums">
                                    {formatThb(item.amount, locale)}
                                </span>
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
        </Workspace>
    );
}
