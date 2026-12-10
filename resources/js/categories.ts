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

export function categoryLabel(category: Pick<Category, 'key' | 'name'>, defaults: DefaultCategory[]): string {
    if (category.name !== null) {
        return category.name;
    }
    const entry = defaults.find((item) => item.key === category.key);
    const language = typeof navigator !== 'undefined' && navigator.language.startsWith('th') ? 'th' : 'en';
    return entry?.[language] ?? category.key ?? '';
}

export function groupCategories(categories: Category[]): CategoryGroups {
    return {
        active: categories.filter((category) => !category.is_hidden),
        hidden: categories.filter((category) => category.is_hidden),
    };
}

export function findHiddenCategoryByName(
    categories: Category[],
    defaults: DefaultCategory[],
    rawName: string,
): Category | undefined {
    const normalized = rawName.trim().toLowerCase();
    if (!normalized) {
        return undefined;
    }
    return categories.find((category) => {
        if (!category.is_hidden) {
            return false;
        }
        if (category.name !== null && category.name.toLowerCase() === normalized) {
            return true;
        }
        return categoryLabel(category, defaults).toLowerCase() === normalized;
    });
}
