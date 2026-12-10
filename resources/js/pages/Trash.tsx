import { router } from '@inertiajs/react';
import { useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { ConfirmDialog } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { formatDateTime, formatThb } from '../format';
import { daysRemainingLabel, type TrashItem } from '../transactions';

interface Props {
    timezone: string;
    items: TrashItem[];
    defaults: DefaultCategory[];
}

type PendingAction = { kind: 'single'; item: TrashItem } | { kind: 'empty' } | null;

export default function Trash({ timezone, items, defaults }: Props) {
    const [pendingAction, setPendingAction] = useState<PendingAction>(null);
    const [busy, setBusy] = useState(false);

    function restoreItem(id: string) {
        setBusy(true);
        router.post(`/trash/${id}/restore`, {}, { preserveScroll: true, onFinish: () => setBusy(false) });
    }

    function executeConfirmedDelete() {
        if (!pendingAction) {
            return;
        }
        setBusy(true);
        const url = pendingAction.kind === 'empty' ? '/trash' : `/trash/${pendingAction.item.id}`;
        router.delete(url, {
            preserveScroll: true,
            onFinish: () => {
                setBusy(false);
                setPendingAction(null);
            },
        });
    }

    const dialogTitle = pendingAction?.kind === 'empty' ? 'Empty Trash?' : 'Delete expense permanently?';
    const dialogMessage =
        pendingAction?.kind === 'empty'
            ? `Permanently delete all ${items.length} item(s) in Trash? This action cannot be undone.`
            : pendingAction
              ? `Permanently delete "${pendingAction.item.title}"? This action cannot be undone.`
              : '';

    return (
        <Workspace title="Trash">
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="muted-text">Items in Trash are permanently deleted after 7 days.</p>
                {items.length > 0 && (
                    <button
                        type="button"
                        className="btn-danger"
                        disabled={busy}
                        onClick={() => setPendingAction({ kind: 'empty' })}
                    >
                        Empty Trash
                    </button>
                )}
            </div>

            {items.length === 0 ? (
                <div className="card">
                    <p className="muted-text">Trash is empty.</p>
                </div>
            ) : (
                <ul>
                    {items.map((item) => (
                        <li key={item.id} className="list-row space-y-3">
                            <div className="flex flex-wrap items-start justify-between gap-4">
                                <div className="min-w-0 space-y-1">
                                    <p className="font-medium">{item.title}</p>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <CategoryBadge item={item} defaults={defaults} />
                                        <span className="badge">{daysRemainingLabel(item.days_remaining)}</span>
                                        <span className="muted-text">
                                            Deleted {formatDateTime(item.deleted_at, timezone)}
                                        </span>
                                    </div>
                                </div>
                                <span className="shrink-0 font-semibold tabular-nums">{formatThb(item.amount)}</span>
                            </div>

                            <div className="flex flex-wrap gap-3">
                                <button
                                    type="button"
                                    className="btn"
                                    disabled={busy}
                                    onClick={() => restoreItem(item.id)}
                                >
                                    Restore
                                </button>
                                <button
                                    type="button"
                                    className="btn-danger"
                                    disabled={busy}
                                    onClick={() => setPendingAction({ kind: 'single', item })}
                                >
                                    Delete permanently
                                </button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            <ConfirmDialog
                open={pendingAction !== null}
                title={dialogTitle}
                message={dialogMessage}
                confirmLabel={pendingAction?.kind === 'empty' ? 'Empty Trash' : 'Delete permanently'}
                busy={busy}
                onConfirm={executeConfirmedDelete}
                onCancel={() => setPendingAction(null)}
            />
        </Workspace>
    );
}
