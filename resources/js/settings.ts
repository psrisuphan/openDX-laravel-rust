import type { Locale, MessageKey } from './i18n';
import type { ThemePreference } from './theme';

export const LOCALE_LABEL_KEYS: Record<Locale, MessageKey> = {
    en: 'settings.language.options.en',
    th: 'settings.language.options.th',
};

export const THEME_LABEL_KEYS: Record<ThemePreference, MessageKey> = {
    system: 'settings.theme.options.system',
    light: 'settings.theme.options.light',
    dark: 'settings.theme.options.dark',
};

export interface SettingsHubLink {
    href: string;
    labelKey: MessageKey;
    descriptionKey: MessageKey;
}

export const SETTINGS_HUB_LINKS: SettingsHubLink[] = [
    {
        href: '/recurring',
        labelKey: 'settings.manage.recurring.label',
        descriptionKey: 'settings.manage.recurring.description',
    },
    {
        href: '/categories',
        labelKey: 'settings.manage.categories.label',
        descriptionKey: 'settings.manage.categories.description',
    },
    {
        href: '/trash',
        labelKey: 'settings.manage.trash.label',
        descriptionKey: 'settings.manage.trash.description',
    },
    {
        href: '/account',
        labelKey: 'settings.manage.account.label',
        descriptionKey: 'settings.manage.account.description',
    },
];

const FALLBACK_TIMEZONES = [
    'America/Chicago',
    'America/Denver',
    'America/Los_Angeles',
    'America/New_York',
    'Asia/Bangkok',
    'Asia/Hong_Kong',
    'Asia/Kolkata',
    'Asia/Seoul',
    'Asia/Singapore',
    'Asia/Tokyo',
    'Australia/Sydney',
    'Europe/Berlin',
    'Europe/London',
    'Europe/Paris',
    'Pacific/Auckland',
    'UTC',
];

/**
 * Resolves an IANA timezone name to the runtime's canonical identity so legacy link aliases
 * (e.g. `Asia/Calcutta` vs `Asia/Kolkata`, `Etc/UTC` vs `UTC`) compare equal.
 */
export function resolveTimezoneIdentity(zone: string): string {
    const trimmed = zone.trim();
    if (!trimmed) {
        return '';
    }
    try {
        return new Intl.DateTimeFormat('en', { timeZone: trimmed }).resolvedOptions().timeZone;
    } catch {
        return trimmed;
    }
}

export function sameTimezone(a: string | null | undefined, b: string | null | undefined): boolean {
    if (!a || !b) {
        return false;
    }
    const idA = resolveTimezoneIdentity(a);
    const idB = resolveTimezoneIdentity(b);
    return idA.length > 0 && idA === idB;
}

/** Finds the option in `options` whose resolved timezone identity matches `target`, falling back to `target`. */
export function matchingTimezoneOption(options: readonly string[], target: string): string {
    return options.find((option) => sameTimezone(option, target)) ?? target;
}

/**
 * Returns IANA timezone options deduplicated by resolved timezone identity so legacy alias names
 * never appear alongside the user's stored zone while keeping `currentTimezone` selectable.
 */
export function supportedTimezones(currentTimezone: string, rawZones?: readonly string[]): string[] {
    let zones: readonly string[] = rawZones ?? FALLBACK_TIMEZONES;
    if (!rawZones) {
        try {
            if (typeof Intl !== 'undefined' && typeof Intl.supportedValuesOf === 'function') {
                const supported = Intl.supportedValuesOf('timeZone');
                if (supported.length > 0) {
                    zones = supported;
                }
            }
        } catch {
            zones = FALLBACK_TIMEZONES;
        }
    }

    const byIdentity = new Map<string, string>();
    const addIfAbsent = (zone: string) => {
        const trimmed = zone.trim();
        if (!trimmed) {
            return;
        }
        const identity = resolveTimezoneIdentity(trimmed);
        if (!byIdentity.has(identity)) {
            byIdentity.set(identity, trimmed);
        }
    };

    // Keep the stored timezone value first so `<select>` always stays bound to the user's saved zone.
    addIfAbsent(currentTimezone);
    for (const zone of zones) {
        addIfAbsent(zone);
    }
    addIfAbsent('UTC');

    return Array.from(byIdentity.values()).sort((a, b) => a.localeCompare(b));
}

export function detectDeviceTimezone(): string | null {
    try {
        const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
        return typeof tz === 'string' && tz.trim().length > 0 ? tz.trim() : null;
    } catch {
        return null;
    }
}
