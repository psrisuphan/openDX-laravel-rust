import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { Workspace } from '../components/Workspace';
import { formatDateTime, formatThb } from '../format';
import type { TransactionDetail as TransactionDetailModel } from '../transactions';

interface Props {
    timezone: string;
    transaction: TransactionDetailModel;
    defaults: DefaultCategory[];
}

export default function TransactionDetail({ timezone, transaction, defaults }: Props) {
    const [deleting, setDeleting] = useState(false);

    function moveToTrash() {
        setDeleting(true);
        router.delete(`/transactions/${transaction.id}`, {
            onFinish: () => setDeleting(false),
        });
    }

    return (
        <Workspace title={transaction.title}>
            <div className="card space-y-5">
                <div className="flex flex-wrap items-baseline justify-between gap-4">
                    <p className="text-3xl font-semibold tabular-nums">{formatThb(transaction.amount)}</p>
                    <CategoryBadge item={transaction} defaults={defaults} />
                </div>

                <dl className="grid gap-3 border-t border-slate-300 pt-4 text-sm sm:grid-cols-2 dark:border-slate-700">
                    <div>
                        <dt className="muted-text">Spent at</dt>
                        <dd className="font-medium">{formatDateTime(transaction.spent_at, timezone)}</dd>
                    </div>
                    <div>
                        <dt className="muted-text">Last updated</dt>
                        <dd className="font-medium">{formatDateTime(transaction.updated_at, timezone)}</dd>
                    </div>
                    <div>
                        <dt className="muted-text">Created</dt>
                        <dd className="font-medium">{formatDateTime(transaction.created_at, timezone)}</dd>
                    </div>
                    {transaction.note && (
                        <div className="sm:col-span-2">
                            <dt className="muted-text">Note</dt>
                            <dd className="mt-1 whitespace-pre-wrap">{transaction.note}</dd>
                        </div>
                    )}
                </dl>

                <div className="flex flex-wrap items-center gap-3 border-t border-slate-300 pt-4 dark:border-slate-700">
                    <Link href={`/transactions/${transaction.id}/edit`} className="btn-primary">
                        Edit
                    </Link>
                    <button type="button" className="btn-danger" disabled={deleting} onClick={moveToTrash}>
                        Move to Trash
                    </button>
                    <Link href="/transactions" className="btn">
                        Back to list
                    </Link>
                </div>
            </div>
        </Workspace>
    );
}
