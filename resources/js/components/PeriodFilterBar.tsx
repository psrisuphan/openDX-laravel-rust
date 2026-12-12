import { type FormEvent, useEffect, useState } from 'react';
import { useI18n } from '../i18n';
import {
    formatPeriodRangeLabel,
    PERIOD_OPTIONS,
    validateCustomRange,
    type PeriodFilters,
    type PeriodKind,
    type PeriodQueryParams,
} from '../reports';
import { FieldError } from './FormControls';

interface PeriodFilterBarProps {
    filters: PeriodFilters;
    error?: string | null;
    busy?: boolean;
    onSelect: (params: PeriodQueryParams) => void;
}

export function PeriodFilterBar({ filters, error, busy = false, onSelect }: PeriodFilterBarProps) {
    const { locale } = useI18n();
    const [customOpen, setCustomOpen] = useState(filters.period === 'custom');
    const [from, setFrom] = useState(filters.start_date);
    const [to, setTo] = useState(filters.end_date);
    const [clientError, setClientError] = useState<string | null>(null);

    useEffect(() => {
        setCustomOpen(filters.period === 'custom');
        setFrom(filters.start_date);
        setTo(filters.end_date);
        setClientError(null);
    }, [filters.period, filters.start_date, filters.end_date]);

    const activePeriod: PeriodKind = customOpen ? 'custom' : filters.period;
    const rangeLabel = formatPeriodRangeLabel(filters, locale);

    function choosePeriod(period: PeriodKind) {
        setClientError(null);
        if (period === 'custom') {
            setFrom(filters.start_date);
            setTo(filters.end_date);
            setCustomOpen(true);
            return;
        }
        setCustomOpen(false);
        // Omit `date` so switching period types anchors on today in the user's timezone.
        onSelect({ period });
    }

    function stepTo(targetDate: string | null) {
        if (!targetDate) {
            return;
        }
        setClientError(null);
        setCustomOpen(false);
        onSelect({ period: filters.period, date: targetDate });
    }

    function applyCustom(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const validationError = validateCustomRange(from, to, locale);
        if (validationError) {
            setClientError(validationError);
            return;
        }
        setClientError(null);
        onSelect({ period: 'custom', from, to });
    }

    return (
        <section aria-label="Date range filter" className="filter-bar">
            <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="filter-tabs" role="group" aria-label="Period type">
                    {PERIOD_OPTIONS.map((option) => (
                        <button
                            key={option.value}
                            type="button"
                            className="filter-tab"
                            aria-pressed={activePeriod === option.value}
                            disabled={busy}
                            onClick={() => choosePeriod(option.value)}
                        >
                            {option.label}
                        </button>
                    ))}
                </div>

                {!customOpen && (
                    <div className="flex flex-wrap items-center gap-2">
                        <button
                            type="button"
                            className="btn"
                            disabled={busy || !filters.prev_date}
                            onClick={() => stepTo(filters.prev_date)}
                            aria-label="Previous period"
                        >
                            Prev
                        </button>
                        <span className="px-2 text-sm font-semibold">{rangeLabel}</span>
                        <button
                            type="button"
                            className="btn"
                            disabled={busy || !filters.next_date}
                            onClick={() => stepTo(filters.next_date)}
                            aria-label="Next period"
                        >
                            Next
                        </button>
                    </div>
                )}
            </div>

            {customOpen && (
                <form onSubmit={applyCustom} className="mt-3 flex flex-wrap items-end gap-3">
                    <label className="field-label min-w-40 flex-1">
                        From
                        <input
                            type="date"
                            className="field-input"
                            value={from}
                            onChange={(event) => setFrom(event.target.value)}
                            required
                        />
                    </label>
                    <label className="field-label min-w-40 flex-1">
                        To
                        <input
                            type="date"
                            className="field-input"
                            value={to}
                            onChange={(event) => setTo(event.target.value)}
                            required
                        />
                    </label>
                    <button type="submit" className="btn-primary" disabled={busy}>
                        Apply range
                    </button>
                </form>
            )}

            <FieldError message={clientError ?? error ?? undefined} />
        </section>
    );
}
