import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { handleUploadTooLarge, useAttachmentField } from '../attachments';
import { categoryLabel, selectableCategories, type Category, type DefaultCategory } from '../categories';
import { AttachmentField } from '../components/AttachmentField';
import { FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import {
    buildTransactionFormState,
    buildTransactionPayload,
    canSubmitTransactionForm,
    type TransactionDetail,
} from '../transactions';

interface Props {
    timezone: string;
    categories: Category[];
    defaults: DefaultCategory[];
    transaction: TransactionDetail | null;
}

export default function TransactionForm({ timezone, categories, defaults, transaction }: Props) {
    const isEditing = transaction !== null;
    const selectable = selectableCategories(categories, transaction?.category_id ?? null);
    const noSelectableCategories = selectable.length === 0;
    const initial = buildTransactionFormState(transaction, selectable, timezone);

    const form = useForm({ ...initial, spent_at: '' });
    const attachmentController = useAttachmentField({
        existingAttachment: transaction?.attachment ?? null,
        removeAttachment: form.data.remove_attachment,
        serverError: form.errors.attachment,
        onSelectFile: (file) => form.setData('attachment', file),
        onToggleRemove: (remove) => form.setData('remove_attachment', remove),
        onClearServerError: () => form.clearErrors('attachment'),
    });

    const canSubmit = canSubmitTransactionForm(
        form.processing,
        noSelectableCategories,
        attachmentController.compressing,
        attachmentController.clientError !== null,
    );

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canSubmit) {
            return;
        }
        form.transform((data) => buildTransactionPayload(data, initial, transaction, timezone));
        const submitOptions = {
            preserveScroll: true,
            onHttpException: (response: { status: number }) =>
                handleUploadTooLarge(response, (message) => form.setError('attachment', message)),
        };

        if (isEditing) {
            form.put(`/transactions/${transaction.id}`, submitOptions);
        } else {
            form.post('/transactions', submitOptions);
        }
    }

    const cancelHref = isEditing ? `/transactions/${transaction.id}` : '/transactions';

    return (
        <Workspace title={isEditing ? 'Edit expense' : 'Add expense'}>
            {form.errors.version && (
                <div role="alert" className="alert-banner mb-6 flex flex-wrap items-center justify-between gap-3">
                    <span>{form.errors.version}</span>
                    {isEditing && (
                        <Link href={`/transactions/${transaction.id}/edit`} className="btn">
                            Reload latest
                        </Link>
                    )}
                </div>
            )}

            {noSelectableCategories && (
                <div role="alert" className="alert-banner mb-6 flex flex-wrap items-center justify-between gap-3">
                    <span>All categories are hidden. Unhide or add a category before recording an expense.</span>
                    <Link href="/categories" className="btn">
                        Manage categories
                    </Link>
                </div>
            )}

            <form onSubmit={submit} className="card space-y-5">
                <div>
                    <label className="field-label">
                        Title
                        <input
                            className="field-input"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            required
                            maxLength={100}
                            placeholder="Lunch, coffee, groceries..."
                        />
                    </label>
                    <FieldError message={form.errors.title} />
                </div>

                <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                        <label className="field-label">
                            Amount (THB)
                            <input
                                className="field-input"
                                type="text"
                                inputMode="decimal"
                                value={form.data.amount}
                                onChange={(event) => form.setData('amount', event.target.value)}
                                required
                                placeholder="0.00"
                            />
                        </label>
                        <FieldError message={form.errors.amount} />
                    </div>

                    <div>
                        <label className="field-label">
                            Category
                            <select
                                className="field-input"
                                value={form.data.category_id}
                                onChange={(event) => form.setData('category_id', event.target.value)}
                                required
                            >
                                {selectable.map((category) => (
                                    <option key={category.id} value={category.id}>
                                        {categoryLabel(category, defaults)}
                                        {category.is_hidden ? ' (hidden)' : ''}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <FieldError message={form.errors.category_id} />
                    </div>
                </div>

                <div>
                    <label className="field-label">
                        Spent at ({timezone})
                        <input
                            className="field-input"
                            type="datetime-local"
                            value={form.data.spent_at_local}
                            onChange={(event) => form.setData('spent_at_local', event.target.value)}
                            required
                        />
                    </label>
                    <FieldError message={form.errors.spent_at} />
                </div>

                <div>
                    <label className="field-label">
                        Note (optional)
                        <textarea
                            className="field-input min-h-24"
                            value={form.data.note}
                            onChange={(event) => form.setData('note', event.target.value)}
                            maxLength={1000}
                            rows={3}
                        />
                    </label>
                    <FieldError message={form.errors.note} />
                </div>

                <AttachmentField controller={attachmentController} disabled={form.processing} />

                <div className="flex flex-wrap items-center gap-3">
                    <button type="submit" className="btn-primary" disabled={!canSubmit}>
                        {isEditing ? 'Save changes' : 'Save expense'}
                    </button>
                    <Link href={cancelHref} className="btn">
                        Cancel
                    </Link>
                </div>
            </form>
        </Workspace>
    );
}
