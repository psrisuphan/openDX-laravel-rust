import type { DefaultCategory } from '../categories';
import { transactionCategoryLabel, type TransactionCategoryRef } from '../transactions';

export function CategoryBadge({ item, defaults }: { item: TransactionCategoryRef; defaults: DefaultCategory[] }) {
    const label = transactionCategoryLabel(item, defaults);

    return (
        <span className="badge">
            <span>{label}</span>
            {item.category_is_hidden && <span className="muted-text">(hidden)</span>}
        </span>
    );
}
