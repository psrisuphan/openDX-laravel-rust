import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import { categoryLabel, selectableCategories, type Category, type DefaultCategory } from '../categories';
import { FieldError } from '../components/FormControls';
import { TagsInput } from '../components/TagsInput';
import { Workspace } from '../components/Workspace';
import { useI18n } from '../i18n';
import {
    buildRecurringFormState,
    buildRecurringPayload,
    canSubmitRecurringForm,
    FREQUENCY_UNITS,
    type FrequencyUnit,
    type RecurringRuleItem,
} from '../recurring';
import { commitPendingTag, paymentMethodHint } from '../tags';

interface Props {
    timezone: string;
    categories: Category[];
    defaults: DefaultCategory[];
    rule: RecurringRuleItem | null;
}

export default function RecurringForm({ timezone, categories, defaults, rule }: Props) {
    const { locale, translateServerMessage } = useI18n();
    const isEditing = rule !== null;
    const selectable = selectableCategories(categories, rule?.category_id ?? null);
    const noSelectableCategories = selectable.length === 0;
    const initial = buildRecurringFormState(rule, selectable, timezone);

    const form = useForm(initial);
    const [pendingTag, setPendingTag] = useState('');
    const [tagClientError, setTagClientError] = useState<string | null>(null);

    const localPaymentMethodHint = paymentMethodHint(form.data.payment_method, locale);
    const canSubmit = canSubmitRecurringForm(form.processing, noSelectableCategories, localPaymentMethodHint !== null);

    function handleTagsChange(nextTags: string[]) {
        form.setData('tags', nextTags);
        form.clearErrors('tags');
    }

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (!canSubmit) {
            return;
        }
        const committedTags = commitPendingTag(form.data.tags, pendingTag, locale);
        if (committedTags.error) {
            setTagClientError(committedTags.error);
            return;
        }
        if (pendingTag.trim().length > 0) {
            form.setData('tags', committedTags.tags);
            setPendingTag('');
        }
        setTagClientError(null);
        form.transform((data) => buildRecurringPayload(data, committedTags.tags));

        if (isEditing) {
            form.put(`/recurring/${rule.id}`, { preserveScroll: true });
        } else {
            form.post('/recurring', { preserveScroll: true });
        }
    }

    return (
        <Workspace title={isEditing ? 'Edit recurring rule' : 'Add recurring rule'}>
            {form.errors.version && (
                <div role="alert" className="alert-banner mb-6 flex flex-wrap items-center justify-between gap-3">
                    <span>{translateServerMessage(form.errors.version)}</span>
                    {isEditing && (
                        <Link href={`/recurring/${rule.id}/edit`} className="btn">
                            Reload latest
                        </Link>
                    )}
                </div>
            )}

            {noSelectableCategories && (
                <div role="alert" className="alert-banner mb-6 flex flex-wrap items-center justify-between gap-3">
                    <span>All categories are hidden. Unhide or add a category before creating a recurring rule.</span>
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
                            placeholder="Rent, internet, streaming..."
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
                                        {categoryLabel(category, defaults, locale)}
                                        {category.is_hidden ? ' (hidden)' : ''}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <FieldError message={form.errors.category_id} />
                    </div>
                </div>

                <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                        <label className="field-label">
                            Repeat every
                            <input
                                className="field-input"
                                type="number"
                                min={1}
                                max={1000}
                                value={form.data.frequency_interval}
                                onChange={(event) => form.setData('frequency_interval', event.target.value)}
                                required
                            />
                        </label>
                        <FieldError message={form.errors.frequency_interval} />
                    </div>

                    <div>
                        <label className="field-label">
                            Frequency unit
                            <select
                                className="field-input"
                                value={form.data.frequency_unit}
                                onChange={(event) =>
                                    form.setData('frequency_unit', event.target.value as FrequencyUnit)
                                }
                                required
                            >
                                {FREQUENCY_UNITS.map((option) => (
                                    <option key={option.value} value={option.value}>
                                        {option.label}
                                    </option>
                                ))}
                            </select>
                        </label>
                        <FieldError message={form.errors.frequency_unit} />
                    </div>
                </div>

                <div className="grid gap-4 sm:grid-cols-2">
                    <div>
                        <label className="field-label">
                            Start date ({timezone})
                            <input
                                className="field-input"
                                type="date"
                                value={form.data.start_date}
                                onChange={(event) => form.setData('start_date', event.target.value)}
                                required
                            />
                        </label>
                        <p className="muted-text mt-1">
                            Past occurrences before today are not created; the start date anchors the cycle day.
                        </p>
                        <FieldError message={form.errors.start_date} />
                    </div>

                    <div>
                        <label className="field-label">
                            End date (optional)
                            <input
                                className="field-input"
                                type="date"
                                value={form.data.end_date}
                                min={form.data.start_date || undefined}
                                onChange={(event) => form.setData('end_date', event.target.value)}
                            />
                        </label>
                        <FieldError message={form.errors.end_date} />
                    </div>
                </div>

                <div>
                    <label className="field-label">
                        Payment method (optional)
                        <input
                            className="field-input"
                            type="text"
                            value={form.data.payment_method}
                            onChange={(event) => form.setData('payment_method', event.target.value)}
                            placeholder="Cash, PromptPay, credit card..."
                        />
                    </label>
                    <FieldError message={localPaymentMethodHint ?? form.errors.payment_method} />
                </div>

                <TagsInput
                    tags={form.data.tags}
                    pendingTag={pendingTag}
                    onChange={handleTagsChange}
                    onPendingTagChange={setPendingTag}
                    clientError={tagClientError}
                    onClientErrorChange={setTagClientError}
                    serverError={form.errors.tags}
                    disabled={form.processing}
                />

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
                    <button type="submit" className="btn-primary" disabled={!canSubmit}>
                        {isEditing ? 'Save rule' : 'Create rule'}
                    </button>
                    <Link href="/recurring" className="btn">
                        Cancel
                    </Link>
                </div>
            </form>
        </Workspace>
    );
}
