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

/** Returns IANA timezone identifiers supported by the runtime, always including `currentTimezone`. */
export function supportedTimezones(currentTimezone: string): string[] {
    let zones: string[] = FALLBACK_TIMEZONES;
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

    const unique = new Set(zones);
    if (currentTimezone.trim()) {
        unique.add(currentTimezone.trim());
    }
    if (!unique.has('UTC')) {
        unique.add('UTC');
    }
    return Array.from(unique).sort((a, b) => a.localeCompare(b));
}

export function detectDeviceTimezone(): string | null {
    try {
        const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
        return typeof tz === 'string' && tz.trim().length > 0 ? tz.trim() : null;
    } catch {
        return null;
    }
}
