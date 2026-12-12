import type { DefaultCategory } from '../categories';
import { formatThb } from '../format';
import { computePieSlices, summaryCountLabel, type CategoryBreakdownItem } from '../reports';

interface CategoryPieChartProps {
    items: CategoryBreakdownItem[];
    defaults: DefaultCategory[];
}

export function CategoryPieChart({ items, defaults }: CategoryPieChartProps) {
    const slices = computePieSlices(items, defaults);

    if (slices.length === 0) {
        return (
            <div className="card">
                <p className="muted-text">No paid expenses in this period.</p>
            </div>
        );
    }

    const summaryAria = slices.map((slice) => `${slice.label}: ${slice.percentageLabel}`).join(', ');

    return (
        <figure className="card pie-layout">
            <svg
                viewBox="0 0 200 200"
                className="pie-svg"
                role="img"
                aria-label={`Spending by category: ${summaryAria}`}
            >
                {slices.map((slice) =>
                    slice.isFullCircle ? (
                        <circle key={slice.categoryId} cx={100} cy={100} r={90} fill={slice.colorHex} />
                    ) : (
                        <path key={slice.categoryId} d={slice.pathData} fill={slice.colorHex} />
                    ),
                )}
            </svg>

            <figcaption className="min-w-0 flex-1">
                <h3 className="section-title">Spending by category</h3>
                <ul>
                    {slices.map((slice) => (
                        <li key={slice.categoryId} className="list-row flex items-center justify-between gap-4">
                            <div className="flex min-w-0 items-center gap-2.5">
                                <span
                                    className="color-dot"
                                    style={{ backgroundColor: slice.colorHex }}
                                    aria-hidden="true"
                                />
                                <div className="min-w-0">
                                    <p className="truncate font-medium">
                                        {slice.label}
                                        {slice.isHidden && <span className="muted-text ml-1">(hidden)</span>}
                                    </p>
                                    <p className="muted-text">{summaryCountLabel(slice.transactionCount)}</p>
                                </div>
                            </div>
                            <div className="shrink-0 text-right tabular-nums">
                                <p className="font-semibold">{formatThb(slice.total)}</p>
                                <p className="muted-text">{slice.percentageLabel}</p>
                            </div>
                        </li>
                    ))}
                </ul>
            </figcaption>
        </figure>
    );
}
