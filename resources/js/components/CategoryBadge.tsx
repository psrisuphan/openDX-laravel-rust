import { categoryColorHex, type DefaultCategory } from '../categories';
import { transactionCategoryLabel, type TransactionCategoryRef } from '../transactions';

export function CategoryBadge({ item, defaults }: { item: TransactionCategoryRef; defaults: DefaultCategory[] }) {
    const label = transactionCategoryLabel(item, defaults);

    return (
        <span className="badge">
            <span
                className="color-dot"
                style={{ backgroundColor: categoryColorHex(item.category_color) }}
                aria-hidden="true"
            />
            <span>{label}</span>
            {item.category_is_hidden && <span className="muted-text">(hidden)</span>}
        </span>
    );
}
