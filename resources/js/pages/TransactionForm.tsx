import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { categoryLabel, type Category, type DefaultCategory } from '../categories';
import { FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { dateTimeLocalToIso } from '../format';
import { buildTransactionFormState, type TransactionDetail } from '../transactions';

interface Props {
    timezone: string;
    categories: Category[];
    defaults: DefaultCategory[];
    transaction: TransactionDetail | null;
}

export default function TransactionForm({ timezone, categories, defaults, transaction }: Props) {
    const isEditing = transaction !== null;
    const initial = buildTransactionFormState(transaction, categories, timezone);

    const form = useForm({
        version: initial.version,
        title: initial.title,
        amount: initial.amount,
        category_id: initial.category_id,
        spent_at_local: initial.spent_at_local,
        spent_at: '',
        note: initial.note,
    });

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        form.transform((data) => ({
            version: data.version,
            title: data.title,
            amount: data.amount,
            category_id: data.category_id,
            spent_at: dateTimeLocalToIso(data.spent_at_local, timezone),
            note: data.note,
        }));

        if (isEditing) {
            form.put(`/transactions/${transaction.id}`, { preserveScroll: true });
        } else {
            form.post('/transactions', { preserveScroll: true });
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
                                {categories.map((category) => (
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

                <div className="flex flex-wrap items-center gap-3">
                    <button type="submit" className="btn-primary" disabled={form.processing}>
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
