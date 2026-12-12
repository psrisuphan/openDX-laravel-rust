import { router } from '@inertiajs/react';
import { useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { ConfirmDialog } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { formatDateTime, formatThb } from '../format';
import { useI18n } from '../i18n';
import {
    daysRemainingLabel,
    trashActionUrl,
    trashDialogCopy,
    type TrashItem,
    type TrashPendingAction,
} from '../transactions';

interface Props {
    timezone: string;
    items: TrashItem[];
    defaults: DefaultCategory[];
}

export default function Trash({ timezone, items, defaults }: Props) {
    const { locale } = useI18n();
    const [pendingAction, setPendingAction] = useState<TrashPendingAction>(null);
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
        router.delete(trashActionUrl(pendingAction), {
            preserveScroll: true,
            onFinish: () => {
                setBusy(false);
                setPendingAction(null);
            },
        });
    }

    const dialog = trashDialogCopy(pendingAction, items.length);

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
                                            Deleted {formatDateTime(item.deleted_at, timezone, locale)}
                                        </span>
                                    </div>
                                </div>
                                <span className="shrink-0 font-semibold tabular-nums">
                                    {formatThb(item.amount, locale)}
                                </span>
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
                title={dialog.title}
                message={dialog.message}
                confirmLabel={dialog.confirmLabel}
                busy={busy}
                onConfirm={executeConfirmedDelete}
                onCancel={() => setPendingAction(null)}
            />
        </Workspace>
    );
}
