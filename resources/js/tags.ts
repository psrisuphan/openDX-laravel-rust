import { translate, type Locale } from './i18n';

export const MAX_TAGS = 10;
export const MAX_TAG_CHARS = 50;
export const MAX_PAYMENT_METHOD_CHARS = 50;

export interface TagMutationResult {
    tags: string[];
    error: string | null;
}

export function unicodeCharCount(value: string): number {
    return Array.from(value).length;
}

export function tagsEqualIgnoreCase(a: string, b: string | null | undefined): boolean {
    if (!b) {
        return false;
    }
    return a.toLowerCase() === b.toLowerCase();
}

export function addTag(tags: string[], rawInput: string, locale: Locale = 'en'): TagMutationResult {
    const trimmed = rawInput.trim();
    if (trimmed.length === 0) {
        return { tags, error: translate(locale, 'validation.tags.empty') };
    }
    if (unicodeCharCount(trimmed) > MAX_TAG_CHARS) {
        return { tags, error: translate(locale, 'validation.tags.tooLong', { max: MAX_TAG_CHARS }) };
    }
    if (tags.some((existing) => tagsEqualIgnoreCase(existing, trimmed))) {
        return { tags, error: translate(locale, 'validation.tags.duplicate') };
    }
    if (tags.length >= MAX_TAGS) {
        return { tags, error: translate(locale, 'validation.tags.maxCount', { max: MAX_TAGS }) };
    }
    return { tags: [...tags, trimmed], error: null };
}

/**
 * Commits any pending text typed in the tag input before submitting the form so users do not lose
 * a tag they forgot to press Enter on. Blank input leaves `tags` unchanged.
 */
export function commitPendingTag(tags: string[], pendingInput: string, locale: Locale = 'en'): TagMutationResult {
    if (pendingInput.trim().length === 0) {
        return { tags, error: null };
    }
    return addTag(tags, pendingInput, locale);
}

export function removeTag(tags: string[], index: number): string[] {
    return tags.filter((_, currentIndex) => currentIndex !== index);
}

export function shouldAddTagOnKey(event: {
    key: string;
    isComposing?: boolean;
    nativeEvent?: { isComposing?: boolean };
}): boolean {
    if (event.isComposing || event.nativeEvent?.isComposing) {
        return false;
    }
    return event.key === 'Enter';
}

export function tagChipState(tag: string, activeTag: string | null): { isSelected: boolean; className: string } {
    const isSelected = tagsEqualIgnoreCase(tag, activeTag);
    return {
        isSelected,
        className: isSelected ? 'tag-chip tag-chip-active' : 'tag-chip',
    };
}

export function toggleTagFilter(activeTag: string | null, clickedTag: string): string | null {
    return tagsEqualIgnoreCase(clickedTag, activeTag) ? null : clickedTag;
}

export function paymentMethodHint(raw: string, locale: Locale = 'en'): string | null {
    const trimmed = raw.trim();
    if (unicodeCharCount(trimmed) > MAX_PAYMENT_METHOD_CHARS) {
        return translate(locale, 'validation.paymentMethod.tooLong', { max: MAX_PAYMENT_METHOD_CHARS });
    }
    return null;
}
