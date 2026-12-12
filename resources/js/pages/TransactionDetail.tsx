import { Link, router } from '@inertiajs/react';
import { useEffect, useState } from 'react';
import { attachmentMetaLabel } from '../attachments';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { Workspace } from '../components/Workspace';
import { formatDateTime, formatThb } from '../format';
import { tagFilterHref, type TransactionDetail as TransactionDetailModel } from '../transactions';

interface Props {
    timezone: string;
    transaction: TransactionDetailModel;
    defaults: DefaultCategory[];
}

export default function TransactionDetail({ timezone, transaction, defaults }: Props) {
    const [deleting, setDeleting] = useState(false);
    const [imageError, setImageError] = useState(false);
    const [reloadingImage, setReloadingImage] = useState(false);

    const attachment = transaction.attachment;

    useEffect(() => {
        setImageError(false);
    }, [attachment?.url]);

    function moveToTrash() {
        setDeleting(true);
        router.delete(`/transactions/${transaction.id}`, {
            onFinish: () => setDeleting(false),
        });
    }

    function reloadAttachment() {
        setReloadingImage(true);
        router.reload({
            only: ['transaction'],
            onFinish: () => setReloadingImage(false),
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
                    {transaction.payment_method && (
                        <div>
                            <dt className="muted-text">Payment method</dt>
                            <dd className="font-medium">{transaction.payment_method}</dd>
                        </div>
                    )}
                    {transaction.tags.length > 0 && (
                        <div className="sm:col-span-2">
                            <dt className="muted-text">Tags</dt>
                            <dd className="mt-1.5 flex flex-wrap gap-2">
                                {transaction.tags.map((tag) => (
                                    <Link
                                        key={tag}
                                        href={tagFilterHref(tag, transaction.spent_at, timezone)}
                                        className="tag-chip"
                                    >
                                        #{tag}
                                    </Link>
                                ))}
                            </dd>
                        </div>
                    )}
                    {transaction.note && (
                        <div className="sm:col-span-2">
                            <dt className="muted-text">Note</dt>
                            <dd className="mt-1 whitespace-pre-wrap">{transaction.note}</dd>
                        </div>
                    )}
                </dl>

                {attachment && (
                    <section className="space-y-3 border-t border-slate-300 pt-4 dark:border-slate-700">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h2 className="section-title mb-0">Receipt</h2>
                            <span className="muted-text">
                                {attachmentMetaLabel(attachment.width, attachment.height)}
                            </span>
                        </div>

                        {imageError ? (
                            <div className="alert-banner flex flex-wrap items-center justify-between gap-3">
                                <span>Receipt image could not be loaded (the temporary link may have expired).</span>
                                <button
                                    type="button"
                                    className="btn"
                                    disabled={reloadingImage}
                                    onClick={reloadAttachment}
                                >
                                    Reload image
                                </button>
                            </div>
                        ) : (
                            <div className="attachment-frame space-y-3">
                                <img
                                    src={attachment.url}
                                    alt={`Receipt for ${transaction.title}`}
                                    width={attachment.width}
                                    height={attachment.height}
                                    className="attachment-preview"
                                    onError={() => setImageError(true)}
                                />
                                <div>
                                    <a href={attachment.url} target="_blank" rel="noopener noreferrer" className="btn">
                                        Open full size
                                    </a>
                                </div>
                            </div>
                        )}
                    </section>
                )}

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
