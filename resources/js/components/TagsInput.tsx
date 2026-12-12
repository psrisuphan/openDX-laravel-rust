import type { KeyboardEvent } from 'react';
import { useI18n } from '../i18n';
import { addTag, MAX_TAGS, removeTag, shouldAddTagOnKey } from '../tags';
import { FieldError } from './FormControls';

interface Props {
    tags: string[];
    pendingTag: string;
    onChange: (tags: string[]) => void;
    onPendingTagChange: (value: string) => void;
    clientError: string | null;
    onClientErrorChange: (error: string | null) => void;
    serverError?: string;
    disabled?: boolean;
}

export function TagsInput({
    tags,
    pendingTag,
    onChange,
    onPendingTagChange,
    clientError,
    onClientErrorChange,
    serverError,
    disabled = false,
}: Props) {
    const { locale } = useI18n();
    const displayedError = clientError ?? serverError;
    const atLimit = tags.length >= MAX_TAGS;

    function handleAdd() {
        const result = addTag(tags, pendingTag, locale);
        if (result.error) {
            onClientErrorChange(result.error);
            return;
        }
        onChange(result.tags);
        onPendingTagChange('');
        onClientErrorChange(null);
    }

    function handleKeyDown(event: KeyboardEvent<HTMLInputElement>) {
        if (!shouldAddTagOnKey(event)) {
            return;
        }
        event.preventDefault();
        handleAdd();
    }

    function handleInputChange(value: string) {
        onPendingTagChange(value);
        if (clientError) {
            onClientErrorChange(null);
        }
    }

    function handleRemove(index: number) {
        onChange(removeTag(tags, index));
        if (clientError) {
            onClientErrorChange(null);
        }
    }

    return (
        <div className="space-y-2">
            <div className="flex flex-wrap items-end gap-2">
                <label className="field-label flex-1">
                    Tags (optional)
                    <input
                        type="text"
                        className="field-input"
                        value={pendingTag}
                        onChange={(event) => handleInputChange(event.target.value)}
                        onKeyDown={handleKeyDown}
                        disabled={disabled}
                        placeholder="coffee, work, trip..."
                    />
                </label>
                <button
                    type="button"
                    className="btn"
                    disabled={disabled || (atLimit && pendingTag.trim().length === 0)}
                    onClick={handleAdd}
                >
                    Add tag
                </button>
            </div>
            <p className="muted-text">
                {tags.length}/{MAX_TAGS} tags · press Enter or Add tag.
            </p>
            <FieldError message={displayedError ?? undefined} />

            {tags.length > 0 && (
                <ul className="flex flex-wrap gap-2" aria-label="Selected tags">
                    {tags.map((tag, index) => (
                        <li key={tag}>
                            <button
                                type="button"
                                className="tag-chip"
                                disabled={disabled}
                                onClick={() => handleRemove(index)}
                                aria-label={`Remove tag ${tag}`}
                            >
                                <span>#{tag}</span>
                                <span aria-hidden="true">×</span>
                            </button>
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}
