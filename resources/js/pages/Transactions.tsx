import { InfiniteScroll, Link, router } from '@inertiajs/react';
import { type FormEvent, useEffect, useRef, useState } from 'react';
import type { DefaultCategory } from '../categories';
import { CategoryBadge } from '../components/CategoryBadge';
import { FieldError } from '../components/FormControls';
import { PeriodFilterBar } from '../components/PeriodFilterBar';
import { Workspace } from '../components/Workspace';
import { formatDateHeading, formatThb, formatTimeOnly } from '../format';
import { useI18n } from '../i18n';
import {
    buildPeriodHref,
    formatPeriodRangeLabel,
    periodSelectionFromFilters,
    type PeriodFilters,
    type PeriodQueryParams,
    type PeriodTotals,
} from '../reports';
import { tagChipState, toggleTagFilter } from '../tags';
import {
    buildTransactionsReloadParams,
    canClearSearch,
    dayTotalLabel,
    effectiveSearchForTagAction,
    groupTransactionsByDay,
    pendingDueDate,
    pendingSectionHeading,
    pendingToggleLabel,
    searchValidationHint,
    shouldAutoReloadSearch,
    shouldReloadOnClear,
    TRANSACTIONS_RELOAD_PROPS,
    transactionsEmptyMessage,
    transactionsSummaryHeading,
    transactionsSummarySubtext,
    type CursorPaginator,
    type PendingTransactionItem,
    type TransactionListItem,
} from '../transactions';

interface Props {
    timezone: string;
    filters: PeriodFilters;
    totals: PeriodTotals;
    pendingTransactions: PendingTransactionItem[];
    transactions: CursorPaginator<TransactionListItem>;
    defaults: DefaultCategory[];
    searchQuery: string;
    isSearching: boolean;
    activeTag: string | null;
    filterError: string | null;
    searchError: string | null;
    tagError: string | null;
}

export default function Transactions({
    timezone,
    filters,
    totals,
    pendingTransactions,
    transactions,
    defaults,
    searchQuery,
    isSearching,
    activeTag,
    filterError,
    searchError,
    tagError,
}: Props) {
    const { locale } = useI18n();
    const [queryText, setQueryText] = useState(searchQuery);
    const [reloading, setReloading] = useState(false);
    const [showPending, setShowPending] = useState(true);
    const [confirmingId, setConfirmingId] = useState<string | null>(null);
    const debounceTimerRef = useRef<number | null>(null);
    const lastRequestedSearchRef = useRef(searchQuery);

    useEffect(() => {
        setQueryText(searchQuery);
        lastRequestedSearchRef.current = searchQuery;
    }, [searchQuery]);

    const dayGroups = groupTransactionsByDay(transactions.data);
    const localSearchHint = searchValidationHint(queryText, locale);
    const displayedSearchError = localSearchHint ?? searchError ?? undefined;
    const activePeriodLabel = formatPeriodRangeLabel(filters, locale);

    function cancelPendingSearch() {
        if (debounceTimerRef.current !== null) {
            window.clearTimeout(debounceTimerRef.current);
            debounceTimerRef.current = null;
        }
    }

    function reloadList(period: PeriodQueryParams, search: string, tag: string | null) {
        cancelPendingSearch();
        lastRequestedSearchRef.current = search.trim();
        setReloading(true);
        router.reload({
            data: buildTransactionsReloadParams(period, search, tag),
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
            reloadList(periodSelectionFromFilters(filters), queryText, activeTag);
        }, 300);
        return () => cancelPendingSearch();
    }, [queryText, searchQuery, isSearching, filters, activeTag]);

    function handlePeriodSelect(period: PeriodQueryParams) {
        setQueryText('');
        reloadList(period, '', activeTag);
    }

    function handleSearchSubmit(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (localSearchHint) {
            return;
        }
        reloadList(periodSelectionFromFilters(filters), queryText, activeTag);
    }

    function handleClearSearch() {
        setQueryText('');
        if (shouldReloadOnClear(isSearching, searchQuery, searchError)) {
            reloadList(periodSelectionFromFilters(filters), '', activeTag);
        }
    }

    function handleTagClick(tag: string) {
        const nextTag = toggleTagFilter(activeTag, tag);
        const activeQuery = effectiveSearchForTagAction(queryText, searchQuery, isSearching);
        reloadList(periodSelectionFromFilters(filters), activeQuery, nextTag);
    }

    function handleClearTag() {
        const activeQuery = effectiveSearchForTagAction(queryText, searchQuery, isSearching);
        reloadList(periodSelectionFromFilters(filters), activeQuery, null);
    }

    function handleQuickConfirm(id: string) {
        setConfirmingId(id);
        router.post(
            `/transactions/${id}/confirm`,
            {},
            {
                preserveScroll: true,
                onFinish: () => setConfirmingId(null),
            },
        );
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
                        Search expenses (title, tag, or note, all dates)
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

                <FieldError message={tagError ?? undefined} />
                {activeTag && (
                    <div className="active-filter-strip">
                        <span>
                            Filtered by tag: <strong>#{activeTag}</strong>
                        </span>
                        <button type="button" className="btn" disabled={reloading} onClick={handleClearTag}>
                            Clear tag
                        </button>
                    </div>
                )}
            </div>

            <div className="summary-strip mb-6" aria-busy={reloading}>
                <div>
                    <p className="text-sm font-medium">
                        {transactionsSummaryHeading(isSearching, searchQuery, activeTag, activePeriodLabel)}
                    </p>
                    <p className="muted-text">
                        {transactionsSummarySubtext(totals.paid_count, isSearching, activeTag)}
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-4">
                    <p className="text-2xl font-semibold tabular-nums">{formatThb(totals.paid_total, locale)}</p>
                    {!isSearching && (
                        <Link href={buildPeriodHref('/summary', filters)} className="btn">
                            View summary
                        </Link>
                    )}
                </div>
            </div>

            {pendingTransactions.length > 0 && (
                <section aria-label="Pending expenses" className="pending-card mb-6 space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="section-title mb-0">{pendingSectionHeading(isSearching, activeTag)}</h2>
                            <p className="muted-text tabular-nums">
                                Pending total: {formatThb(totals.pending_total, locale)}
                            </p>
                        </div>
                        <button
                            type="button"
                            className="btn"
                            aria-expanded={showPending}
                            onClick={() => setShowPending((current) => !current)}
                        >
                            {pendingToggleLabel(showPending, pendingTransactions.length)}
                        </button>
                    </div>

                    {showPending && (
                        <ul>
                            {pendingTransactions.map((item) => (
                                <li key={item.id} className="list-row space-y-2">
                                    <div className="flex flex-wrap items-center justify-between gap-3">
                                        <Link
                                            href={`/transactions/${item.id}`}
                                            className="flex min-h-11 min-w-0 flex-1 items-center justify-between gap-4 py-1"
                                        >
                                            <div className="min-w-0 space-y-1">
                                                <p className="truncate font-medium">{item.title}</p>
                                                <div className="flex flex-wrap items-center gap-2">
                                                    <span className="badge-pending">
                                                        Due {pendingDueDate(item, locale)}
                                                    </span>
                                                    <CategoryBadge item={item} defaults={defaults} />
                                                    {item.recurring_rule_id && <span className="badge">Recurring</span>}
                                                    {item.payment_method && (
                                                        <span className="badge">{item.payment_method}</span>
                                                    )}
                                                    {item.has_attachment && <span className="badge">Receipt</span>}
                                                </div>
                                            </div>
                                            <span className="shrink-0 font-semibold tabular-nums">
                                                {formatThb(item.amount, locale)}
                                            </span>
                                        </Link>
                                        <button
                                            type="button"
                                            className="btn"
                                            disabled={reloading || confirmingId === item.id}
                                            onClick={() => handleQuickConfirm(item.id)}
                                        >
                                            Confirm paid
                                        </button>
                                    </div>
                                    {item.tags.length > 0 && (
                                        <ul className="flex flex-wrap gap-2" aria-label="Pending transaction tags">
                                            {item.tags.map((tag) => {
                                                const chip = tagChipState(tag, activeTag);
                                                return (
                                                    <li key={tag}>
                                                        <button
                                                            type="button"
                                                            className={chip.className}
                                                            aria-pressed={chip.isSelected}
                                                            disabled={reloading}
                                                            onClick={() => handleTagClick(tag)}
                                                        >
                                                            #{tag}
                                                        </button>
                                                    </li>
                                                );
                                            })}
                                        </ul>
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            )}

            {dayGroups.length === 0 ? (
                <div className="card">
                    <p className="muted-text">
                        {transactionsEmptyMessage(isSearching, searchQuery, activeTag, activePeriodLabel)}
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
                                    <h2 className="section-title mb-0">{formatDateHeading(group.localDate, locale)}</h2>
                                    <span
                                        className="text-base font-semibold tabular-nums"
                                        aria-label={dayTotalLabel(isSearching, activeTag)}
                                    >
                                        {formatThb(group.total, locale)}
                                    </span>
                                </div>

                                <ul>
                                    {group.items.map((item) => (
                                        <li key={item.id} className="list-row space-y-2">
                                            <Link
                                                href={`/transactions/${item.id}`}
                                                className="flex min-h-11 items-center justify-between gap-4 py-1"
                                            >
                                                <div className="min-w-0 space-y-1">
                                                    <p className="truncate font-medium">{item.title}</p>
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <CategoryBadge item={item} defaults={defaults} />
                                                        {item.is_auto_paid && (
                                                            <span className="badge-auto">Auto-paid</span>
                                                        )}
                                                        {item.recurring_rule_id && (
                                                            <span className="badge">Recurring</span>
                                                        )}
                                                        {item.payment_method && (
                                                            <span className="badge">{item.payment_method}</span>
                                                        )}
                                                        {item.has_attachment && <span className="badge">Receipt</span>}
                                                        <span className="muted-text">
                                                            {formatTimeOnly(item.effective_at, timezone, locale)}
                                                        </span>
                                                    </div>
                                                </div>
                                                <span className="shrink-0 font-semibold tabular-nums">
                                                    {formatThb(item.amount, locale)}
                                                </span>
                                            </Link>
                                            {item.tags.length > 0 && (
                                                <ul className="flex flex-wrap gap-2" aria-label="Transaction tags">
                                                    {item.tags.map((tag) => {
                                                        const chip = tagChipState(tag, activeTag);
                                                        return (
                                                            <li key={tag}>
                                                                <button
                                                                    type="button"
                                                                    className={chip.className}
                                                                    aria-pressed={chip.isSelected}
                                                                    disabled={reloading}
                                                                    onClick={() => handleTagClick(tag)}
                                                                >
                                                                    #{tag}
                                                                </button>
                                                            </li>
                                                        );
                                                    })}
                                                </ul>
                                            )}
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
