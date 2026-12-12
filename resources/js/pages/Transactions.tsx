import { InfiniteScroll, Link, router } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { FieldError } from '../components/FormControls';
import { PeriodFilterBar } from '../components/PeriodFilterBar';
import { Workspace } from '../components/Workspace';
import { formatDateHeading, formatThb, formatTimeOnly } from '../format';
import {
    buildPeriodHref,
    formatPeriodRangeLabel,
    periodSelectionFromFilters,
    type PeriodFilters,
    type PeriodQueryParams,
    type PeriodTotals,
} from '../reports';
import {
    buildTransactionsReloadParams,
    canClearSearch,
    dayTotalLabel,
    groupTransactionsByDay,
    searchValidationHint,
    shouldAutoReloadSearch,
    shouldReloadOnClear,
    TRANSACTIONS_RELOAD_PROPS,
    transactionsEmptyMessage,
    transactionsSummaryHeading,
    transactionsSummarySubtext,
    type CursorPaginator,
    type TransactionListItem,
} from '../transactions';

interface Props {
    timezone: string;
    filters: PeriodFilters;
    totals: PeriodTotals;
    transactions: CursorPaginator<TransactionListItem>;
    defaults: DefaultCategory[];
    searchQuery: string;
    isSearching: boolean;
    filterError: string | null;
    searchError: string | null;
}

export default function Transactions({
    timezone,
    filters,
    totals,
    transactions,
    defaults,
    searchQuery,
    isSearching,
    filterError,
    searchError,
}: Props) {
    const [queryText, setQueryText] = useState(searchQuery);
    const [reloading, setReloading] = useState(false);
    const debounceTimerRef = useRef<number | null>(null);
    const lastRequestedSearchRef = useRef(searchQuery);

    useEffect(() => {
        setQueryText(searchQuery);
        lastRequestedSearchRef.current = searchQuery;
    }, [searchQuery]);

    const dayGroups = groupTransactionsByDay(transactions.data);
    const localSearchHint = searchValidationHint(queryText);
    const displayedSearchError = localSearchHint ?? searchError ?? undefined;
    const activePeriodLabel = formatPeriodRangeLabel(filters);

    function cancelPendingSearch() {
        if (debounceTimerRef.current !== null) {
            window.clearTimeout(debounceTimerRef.current);
            debounceTimerRef.current = null;
        }
    }

    function reloadList(period: PeriodQueryParams, search: string) {
        cancelPendingSearch();
        lastRequestedSearchRef.current = search.trim();
        setReloading(true);
        router.reload({
            data: buildTransactionsReloadParams(period, search),
            only: TRANSACTIONS_RELOAD_PROPS,
            reset: ['transactions'],
            replace: true,
            onFinish: () => setReloading(false),
        });
    }

    useEffect(() => {
        if (
            queryText.trim() === lastRequestedSearchRef.current ||
            !shouldAutoReloadSearch(queryText, searchQuery, isSearching)
        ) {
            return;
        }
        debounceTimerRef.current = window.setTimeout(() => {
            debounceTimerRef.current = null;
            reloadList(periodSelectionFromFilters(filters), queryText);
        }, 300);
        return () => cancelPendingSearch();
    }, [queryText, searchQuery, isSearching, filters]);

    function handlePeriodSelect(period: PeriodQueryParams) {
        setQueryText('');
        reloadList(period, '');
    }

    function handleSearchSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (localSearchHint) {
            return;
        }
        reloadList(periodSelectionFromFilters(filters), queryText);
    }

    function handleClearSearch() {
        setQueryText('');
        if (shouldReloadOnClear(isSearching, searchQuery, searchError)) {
            reloadList(periodSelectionFromFilters(filters), '');
        }
    }

    return (
        <Workspace title="Transactions">
            <div className="mb-6 flex flex-wrap items-center justify-between gap-3">
                <p className="muted-text">Timezone: {timezone}</p>
                <Link href="/transactions/create" className="btn-primary">
                    Add expense
                </Link>
            </div>

            <div className="mb-6 space-y-4">
                <form onSubmit={handleSearchSubmit} className="search-bar" role="search">
                    <label className="field-label flex-1">
                        Search expenses (title or note, all dates)
                        <input
                            type="search"
                            className="field-input"
                            value={queryText}
                            onChange={(event) => setQueryText(event.target.value)}
                            placeholder="Type at least 3 characters..."
                        />
                    </label>
                    <div className="flex flex-wrap items-end gap-2">
                        <button type="submit" className="btn-primary" disabled={reloading || localSearchHint !== null}>
                            Search
                        </button>
                        {canClearSearch(queryText, isSearching) && (
                            <button type="button" className="btn" disabled={reloading} onClick={handleClearSearch}>
                                Clear
                            </button>
                        )}
                    </div>
                </form>
                <FieldError message={displayedSearchError} />

                <PeriodFilterBar filters={filters} error={filterError} busy={reloading} onSelect={handlePeriodSelect} />
            </div>

            <div className="summary-strip mb-6" aria-busy={reloading}>
                <div>
                    <p className="text-sm font-medium">
                        {transactionsSummaryHeading(isSearching, searchQuery, activePeriodLabel)}
                    </p>
                    <p className="muted-text">{transactionsSummarySubtext(totals.paid_count, isSearching)}</p>
                </div>
                <div className="flex flex-wrap items-center gap-4">
                    <p className="text-2xl font-semibold tabular-nums">{formatThb(totals.paid_total)}</p>
                    {!isSearching && (
                        <Link href={buildPeriodHref('/summary', filters)} className="btn">
                            View summary
                        </Link>
                    )}
                </div>
            </div>

            {dayGroups.length === 0 ? (
                <div className="card">
                    <p className="muted-text">
                        {transactionsEmptyMessage(isSearching, searchQuery, activePeriodLabel)}
                    </p>
                </div>
            ) : (
                <InfiniteScroll
                    data="transactions"
                    preserveUrl
                    loading={<p className="muted-text py-4 text-center">Loading more expenses…</p>}
                >
                    <div className="space-y-8">
                        {dayGroups.map((group) => (
                            <section key={group.localDate}>
                                <div className="mb-2 flex items-baseline justify-between gap-4">
                                    <h2 className="section-title mb-0">{formatDateHeading(group.localDate)}</h2>
                                    <span
                                        className="text-base font-semibold tabular-nums"
                                        aria-label={dayTotalLabel(isSearching)}
                                    >
                                        {formatThb(group.total)}
                                    </span>
                                </div>

                                <ul>
                                    {group.items.map((item) => (
                                        <li key={item.id} className="list-row">
                                            <Link
                                                href={`/transactions/${item.id}`}
                                                className="flex min-h-11 items-center justify-between gap-4 py-1"
                                            >
                                                <div className="min-w-0 space-y-1">
                                                    <p className="truncate font-medium">{item.title}</p>
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <CategoryBadge item={item} defaults={defaults} />
                                                        {item.has_attachment && <span className="badge">Receipt</span>}
                                                        <span className="muted-text">
                                                            {formatTimeOnly(item.spent_at, timezone)}
                                                        </span>
                                                    </div>
                                                </div>
                                                <span className="shrink-0 font-semibold tabular-nums">
                                                    {formatThb(item.amount)}
                                                </span>
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            </section>
                        ))}
                    </div>
                </InfiniteScroll>
            )}
        </Workspace>
    );
}
