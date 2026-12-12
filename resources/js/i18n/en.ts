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
    validation: {
        tags: {
            empty: 'Enter a tag before adding.',
            tooLong: 'Each tag must be up to {max} characters.',
            duplicate: 'Duplicate tags are not allowed.',
            maxCount: 'You can add up to {max} tags.',
        },
        paymentMethod: {
            tooLong: 'Enter a payment method up to {max} characters.',
        },
        search: {
            tooShort: 'Enter at least {min} characters to search.',
            tooLong: 'Enter a search term up to {max} characters.',
        },
        period: {
            missingBounds: 'Choose both start and end dates.',
            invalidOrder: 'Start date must be on or before end date.',
        },
        attachment: {
            tooLarge: 'Attachment must not exceed 2 MB.',
            empty: 'The selected file is empty. Choose a valid JPEG, PNG, WebP, or HEIC image.',
            originalTooLarge: 'Image must be 15 MB or smaller.',
            unsupportedType: 'Unsupported file type. Choose a JPEG, PNG, WebP, or HEIC image.',
            heicUnsupported: 'This browser cannot convert HEIC images. Please choose a JPEG, PNG, or WebP image.',
            unreadable: 'Unable to read this image. Please choose a valid JPEG, PNG, WebP, or HEIC file.',
            optimizeFailed: 'Unable to optimize this image in the browser.',
            optimizeRetry: 'Unable to optimize this image in the browser. Please try a smaller image.',
            resizedTooLarge: 'Resized image still exceeds 2 MB. Please choose a smaller image.',
            processFailed: 'Unable to process this image.',
        },
    },
};

export type Messages = typeof en;
