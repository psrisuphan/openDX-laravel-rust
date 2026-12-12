import { router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import {
    categoryLabel,
    findHiddenCategoryByName,
    groupCategories,
    type Category,
    type DefaultCategory,
} from '../categories';
import { FieldError } from '../components/FormControls';
import { Workspace } from '../components/Workspace';
import { useI18n } from '../i18n';

interface Props {
    categories: Category[];
    defaults: DefaultCategory[];
    icons: string[];
    colors: string[];
}

function CategoryForm({ category, props }: { category?: Category; props: Props }) {
    const { locale } = useI18n();
    const form = useForm({
        name: category?.name ?? '',
        icon: category?.icon ?? props.icons[0],
        color: category?.color ?? props.colors[0],
    });

    const hiddenMatch = !category
        ? findHiddenCategoryByName(props.categories, props.defaults, form.data.name, locale)
        : undefined;

    function submit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (category) {
            form.put(`/categories/${category.id}`, { preserveScroll: true });
        } else {
            form.post('/categories', { preserveScroll: true, onSuccess: () => form.reset() });
        }
    }

    function unhideMatchedCategory() {
        if (!hiddenMatch) {
            return;
        }
        router.post(
            `/categories/${hiddenMatch.id}/unhide`,
            {},
            {
                preserveScroll: true,
                onSuccess: () => form.reset(),
            },
        );
    }

    return (
        <form onSubmit={submit} className="grid gap-4 sm:grid-cols-3">
            <div>
                <label className="field-label">
                    Name
                    <input
                        className="field-input"
                        value={form.data.name}
                        onChange={(event) => form.setData('name', event.target.value)}
                        required={!category?.key}
                        maxLength={50}
                        placeholder={category?.key ? categoryLabel(category, props.defaults, locale) : undefined}
                    />
                </label>
                <FieldError message={form.errors.name} />
            </div>
            <div>
                <label className="field-label">
                    Icon
                    <select
                        className="field-input"
                        value={form.data.icon}
                        onChange={(event) => form.setData('icon', event.target.value)}
                    >
                        {props.icons.map((icon) => (
                            <option key={icon}>{icon}</option>
                        ))}
                    </select>
                </label>
                <FieldError message={form.errors.icon} />
            </div>
            <div>
                <label className="field-label">
                    Color
                    <select
                        className="field-input"
                        value={form.data.color}
                        onChange={(event) => form.setData('color', event.target.value)}
                    >
                        {props.colors.map((color) => (
                            <option key={color}>{color}</option>
                        ))}
                    </select>
                </label>
                <FieldError message={form.errors.color} />
            </div>
            {hiddenMatch && (
                <div className="alert-banner flex flex-wrap items-center justify-between gap-3 sm:col-span-3">
                    <span>
                        A hidden category named &ldquo;{categoryLabel(hiddenMatch, props.defaults, locale)}&rdquo;
                        already exists.
                    </span>
                    <button type="button" className="btn" onClick={unhideMatchedCategory}>
                        Unhide instead
                    </button>
                </div>
            )}
            <div className="sm:col-span-3">
                <button className="btn-primary" disabled={form.processing}>
                    {category ? 'Save category' : 'Add category'}
                </button>
            </div>
        </form>
    );
}

function CategorySection({
    title,
    emptyText,
    items,
    hidden,
    props,
}: {
    title: string;
    emptyText: string;
    items: Category[];
    hidden: boolean;
    props: Props;
}) {
    const { locale } = useI18n();

    function toggleVisibility(categoryId: string) {
        router.post(`/categories/${categoryId}/${hidden ? 'unhide' : 'hide'}`, {}, { preserveScroll: true });
    }

    return (
        <section className="mt-8">
            <h2 className="section-title">{title}</h2>
            {items.length === 0 && <p className="muted-text">{emptyText}</p>}
            {items.map((category) => (
                <details key={category.id} className="list-row">
                    <summary className="min-h-11 cursor-pointer py-2">
                        {categoryLabel(category, props.defaults, locale)}
                    </summary>
                    <div className="mt-3">
                        <CategoryForm
                            key={`${category.id}-${category.name ?? ''}-${category.icon}-${category.color}`}
                            category={category}
                            props={props}
                        />
                        <button type="button" className="btn mt-3" onClick={() => toggleVisibility(category.id)}>
                            {hidden ? 'Unhide category' : 'Hide category'}
                        </button>
                    </div>
                </details>
            ))}
        </section>
    );
}

export default function Categories(props: Props) {
    const groups = groupCategories(props.categories);

    return (
        <Workspace title="Categories">
            <CategoryForm props={props} />
            <CategorySection
                title="Active categories"
                emptyText="No active categories."
                items={groups.active}
                hidden={false}
                props={props}
            />
            <CategorySection
                title="Hidden categories"
                emptyText="No hidden categories."
                items={groups.hidden}
                hidden={true}
                props={props}
            />
        </Workspace>
    );
}
