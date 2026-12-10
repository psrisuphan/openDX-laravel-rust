import { Link } from '@inertiajs/react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { Workspace } from '../components/Workspace';
import { formatDateHeading, formatThb, formatTimeOnly } from '../format';
import { groupTransactionsByDay, type DailyTotal, type TransactionListItem } from '../transactions';

interface Props {
    timezone: string;
    transactions: TransactionListItem[];
    dailyTotals: DailyTotal[];
    defaults: DefaultCategory[];
}

export default function Transactions({ timezone, transactions, dailyTotals, defaults }: Props) {
    const dayGroups = groupTransactionsByDay(transactions, dailyTotals);

    return (
        <Workspace title="Transactions">
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="muted-text">Showing all active expenses ({timezone})</p>
                <Link href="/transactions/create" className="btn-primary">
                    Add expense
                </Link>
            </div>

            {dayGroups.length === 0 ? (
                <div className="card">
                    <p className="muted-text">No expenses recorded yet.</p>
                </div>
            ) : (
                <div className="space-y-8">
                    {dayGroups.map((group) => (
                        <section key={group.localDate}>
                            <div className="mb-2 flex items-baseline justify-between gap-4">
                                <h2 className="section-title mb-0">{formatDateHeading(group.localDate)}</h2>
                                <span className="text-base font-semibold tabular-nums">{formatThb(group.total)}</span>
                            </div>

                            <ul>
                                {group.items.map((item) => (
                                    <li key={item.id} className="list-row">
                                        <Link
                                            href={`/transactions/${item.id}`}
                                            className="flex min-h-11 items-center justify-between gap-4 py-1"
                                        >
                                            <div className="min-w-0 space-y-1">
                                                <p className="truncate font-medium">{item.title}</p>
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <CategoryBadge item={item} defaults={defaults} />
                                                    <span className="muted-text">
                                                        {formatTimeOnly(item.spent_at, timezone)}
                                                    </span>
                                                </div>
                                            </div>
                                            <span className="shrink-0 font-semibold tabular-nums">
                                                {formatThb(item.amount)}
                                            </span>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </section>
                    ))}
                </div>
            )}
        </Workspace>
    );
}
