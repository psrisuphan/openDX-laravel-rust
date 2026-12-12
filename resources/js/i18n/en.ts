export const en = {
    settings: {
        title: 'Settings',
        language: {
            heading: 'Language',
            description: 'Stored on this device only. Defaults to your browser language.',
            options: {
                en: 'English',
                th: 'ไทย',
            },
        },
        theme: {
            heading: 'Theme',
            description: 'Stored on this device only. System follows your operating system appearance automatically.',
            options: {
                system: 'System',
                light: 'Light',
                dark: 'Dark',
            },
        },
        timezone: {
            heading: 'Timezone',
            description:
                'Synced across your devices. Changing timezone immediately affects date display, period boundaries, and new expenses or recurring occurrences. Existing pending items keep their original due time; recurring occurrences always display their scheduled date.',
            label: 'Account timezone (IANA)',
            save: 'Save timezone',
            useDevice: 'Use device timezone ({timezone})',
        },
        manage: {
            heading: 'Manage',
            recurring: {
                label: 'Recurring expenses',
                description: 'Manage automatic repeating expense rules.',
            },
            categories: {
                label: 'Categories',
                description: 'Customize, create, hide, or restore expense categories.',
            },
            trash: {
                label: 'Trash',
                description: 'Restore or permanently delete recently removed expenses.',
            },
            account: {
                label: 'Account',
                description: 'View profile details, change password, manage sessions, or delete account.',
            },
        },
    },
};

export type Messages = typeof en;
