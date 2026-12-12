export interface SettingsHubLink {
    href: string;
    key: 'recurring' | 'categories' | 'trash' | 'account';
    label: string;
    description: string;
}

export const SETTINGS_HUB_LINKS: SettingsHubLink[] = [
    {
        href: '/recurring',
        key: 'recurring',
        label: 'Recurring expenses',
        description: 'Manage automatic repeating expense rules.',
    },
    {
        href: '/categories',
        key: 'categories',
        label: 'Categories',
        description: 'Customize, create, hide, or restore expense categories.',
    },
    {
        href: '/trash',
        key: 'trash',
        label: 'Trash',
        description: 'Restore or permanently delete recently removed expenses.',
    },
    {
        href: '/account',
        key: 'account',
        label: 'Account',
        description: 'View profile details, change password, manage sessions, or delete account.',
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
