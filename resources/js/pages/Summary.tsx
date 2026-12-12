import { Deferred, Link, router } from '@inertiajs/react';
import { useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryPieChart } from '../components/CategoryPieChart';
import { PeriodFilterBar } from '../components/PeriodFilterBar';
import { Workspace } from '../components/Workspace';
import { formatThb } from '../format';
import { useI18n } from '../i18n';
import {
    buildPeriodHref,
    buildPeriodQueryParams,
    formatPeriodRangeLabel,
    summaryCountLabel,
    type CategoryBreakdownItem,
    type PeriodFilters,
    type PeriodQueryParams,
    type PeriodTotals,
} from '../reports';

interface Props {
    timezone: string;
    filters: PeriodFilters;
    filterError: string | null;
    totals: PeriodTotals;
    categoryBreakdown?: CategoryBreakdownItem[];
    defaults: DefaultCategory[];
}

export default function Summary({ timezone, filters, filterError, totals, categoryBreakdown, defaults }: Props) {
    const { locale } = useI18n();
    const [loading, setLoading] = useState(false);

    const periodLabel = formatPeriodRangeLabel(filters, locale);
    const transactionsHref = buildPeriodHref('/transactions', filters);

    function handlePeriodSelect(period: PeriodQueryParams) {
        setLoading(true);
        // Full Inertia visit keeps totals eager and categoryBreakdown deferred (design-notes §4);
        // categories and defaults stay cached via inertia::once.
        router.get('/summary', buildPeriodQueryParams(period), {
            preserveState: true,
            replace: true,
            onFinish: () => setLoading(false),
        });
    }

    return (
        <Workspace title="Summary">
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="muted-text">
                    {periodLabel} ({timezone})
                </p>
                <Link href={transactionsHref} className="btn">
                    View transactions
                </Link>
            </div>

            <div className="mb-6">
                <PeriodFilterBar filters={filters} error={filterError} busy={loading} onSelect={handlePeriodSelect} />
            </div>

            <section aria-label="Spending totals" className="stat-grid mb-8" aria-busy={loading}>
                <div className="stat-card">
                    <p className="text-sm font-medium">Paid total</p>
                    <p className="mt-2 text-3xl font-semibold tabular-nums">{formatThb(totals.paid_total, locale)}</p>
                    <p className="muted-text mt-1">{summaryCountLabel(totals.paid_count)}</p>
                </div>

                <div className="stat-card stat-pending">
                    <p className="text-sm font-medium">Pending total</p>
                    <p className="mt-2 text-3xl font-semibold tabular-nums">
                        {formatThb(totals.pending_total, locale)}
                    </p>
                    <p className="muted-text mt-1">{summaryCountLabel(totals.pending_count)}</p>
                </div>
            </section>

            <section aria-label="Category breakdown">
                <Deferred
                    data="categoryBreakdown"
                    fallback={
                        <div className="card" aria-busy="true">
                            <div className="skeleton-block" />
                            <p className="muted-text mt-3">Loading category breakdown…</p>
                        </div>
                    }
                >
                    <CategoryPieChart items={categoryBreakdown ?? []} defaults={defaults} />
                </Deferred>
            </section>
        </Workspace>
    );
}
