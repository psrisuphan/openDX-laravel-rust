import type { Locale } from './i18n';

export interface Category {
    id: string;
    key: string | null;
    name: string | null;
    icon: string;
    color: string;
    is_hidden: boolean;
}

export interface DefaultCategory {
    key: string;
    en: string;
    th: string;
    color: string;
}

export interface CategoryGroups {
    active: Category[];
    hidden: Category[];
}

export const CATEGORY_COLORS: Record<string, string> = {
    amber: '#d97706',
    blue: '#2563eb',
    rose: '#e11d48',
    violet: '#7c3aed',
    teal: '#0d9488',
    red: '#dc2626',
    indigo: '#4f46e5',
    purple: '#9333ea',
    lime: '#65a30d',
    pink: '#db2777',
    cyan: '#0891b2',
    slate: '#64748b',
};

export function categoryColorHex(color: string): string {
    return CATEGORY_COLORS[color] ?? CATEGORY_COLORS.slate;
}

export function categoryLabel(
    category: Pick<Category, 'key' | 'name'>,
    defaults: DefaultCategory[],
    locale: Locale = 'en',
): string {
    if (category.name !== null) {
        return category.name;
    }
    const entry = defaults.find((item) => item.key === category.key);
    return entry?.[locale] ?? category.key ?? '';
}

export function groupCategories(categories: Category[]): CategoryGroups {
    return {
        active: categories.filter((category) => !category.is_hidden),
        hidden: categories.filter((category) => category.is_hidden),
    };
}

/** Excludes hidden categories from selectors unless keeping an existing transaction's category (BR-08). */
export function selectableCategories(categories: Category[], currentCategoryId: string | null): Category[] {
    return categories.filter((category) => !category.is_hidden || category.id === currentCategoryId);
}

export function findHiddenCategoryByName(
    categories: Category[],
    defaults: DefaultCategory[],
    rawName: string,
    locale: Locale = 'en',
): Category | undefined {
    const normalized = rawName.trim().toLowerCase();
    if (!normalized) {
        return undefined;
    }
    return categories.find((category) => {
        if (!category.is_hidden) {
            return false;
        }
        if (category.name !== null) {
            return category.name.toLowerCase() === normalized;
        }
        return (
            categoryLabel(category, defaults, locale).toLowerCase() === normalized ||
            categoryLabel(category, defaults, 'en').toLowerCase() === normalized ||
            categoryLabel(category, defaults, 'th').toLowerCase() === normalized
        );
    });
}
