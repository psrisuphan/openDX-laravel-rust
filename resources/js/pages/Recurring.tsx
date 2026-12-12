import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { ConfirmDialog } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { formatThb } from '../format';
import { useI18n } from '../i18n';
import { deleteRuleDialogCopy, formatFrequency, formatScheduleSummary, type RecurringRuleItem } from '../recurring';

interface Props {
    timezone: string;
    rules: RecurringRuleItem[];
    defaults: DefaultCategory[];
}

export default function Recurring({ timezone, rules, defaults }: Props) {
    const { locale } = useI18n();
    const [pendingDelete, setPendingDelete] = useState<RecurringRuleItem | null>(null);
    const [deleting, setDeleting] = useState(false);

    const dialog = deleteRuleDialogCopy(pendingDelete);

    function confirmDelete() {
        if (!pendingDelete) {
            return;
        }
        setDeleting(true);
        router.delete(`/recurring/${pendingDelete.id}`, {
            onFinish: () => {
                setDeleting(false);
                setPendingDelete(null);
            },
        });
    }

    return (
        <Workspace title="Recurring expenses">
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="muted-text">Pending occurrences are generated up to 3 months ahead ({timezone}).</p>
                <Link href="/recurring/create" className="btn-primary">
                    Add recurring rule
                </Link>
            </div>

            {rules.length === 0 ? (
                <div className="card">
                    <p className="muted-text">No recurring rules yet.</p>
                </div>
            ) : (
                <ul className="space-y-4">
                    {rules.map((rule) => (
                        <li key={rule.id} className="card space-y-3">
                            <div className="flex flex-wrap items-start justify-between gap-4">
                                <div className="min-w-0 space-y-1">
                                    <h2 className="text-lg font-semibold">{rule.title}</h2>
                                    <div className="flex flex-wrap items-center gap-2">
                                        <CategoryBadge item={rule} defaults={defaults} />
                                        <span className="badge">
                                            {formatFrequency(rule.frequency_unit, rule.frequency_interval)}
                                        </span>
                                        {rule.payment_method && <span className="badge">{rule.payment_method}</span>}
                                    </div>
                                    <p className="muted-text">{formatScheduleSummary(rule, locale)}</p>
                                </div>
                                <p className="shrink-0 text-xl font-semibold tabular-nums">
                                    {formatThb(rule.amount, locale)}
                                </p>
                            </div>

                            {rule.tags.length > 0 && (
                                <ul className="flex flex-wrap gap-2" aria-label="Rule tags">
                                    {rule.tags.map((tag) => (
                                        <li key={tag}>
                                            <span className="badge">#{tag}</span>
                                        </li>
                                    ))}
                                </ul>
                            )}

                            {rule.note && <p className="muted-text whitespace-pre-wrap">{rule.note}</p>}

                            <div className="flex flex-wrap items-center gap-3 border-t border-slate-300 pt-3 dark:border-slate-700">
                                <Link href={`/recurring/${rule.id}/edit`} className="btn">
                                    Edit
                                </Link>
                                <button
                                    type="button"
                                    className="btn-danger"
                                    disabled={deleting}
                                    onClick={() => setPendingDelete(rule)}
                                >
                                    Delete
                                </button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            <ConfirmDialog
                open={pendingDelete !== null}
                title={dialog.title}
                message={dialog.message}
                confirmLabel={dialog.confirmLabel}
                busy={deleting}
                onConfirm={confirmDelete}
                onCancel={() => setPendingDelete(null)}
            />
        </Workspace>
    );
}
