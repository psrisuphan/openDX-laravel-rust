import type { Category, DefaultCategory } from './categories';

export interface AuthUser {
    id: string;
    username: string;
    email: string;
}

export interface SharedPageProps {
    name?: string;
    status?: string | null;
    auth?: {
        user: AuthUser | null;
    };
    categories?: Category[] | null;
    defaults?: DefaultCategory[];
    unreadNotificationsCount?: number | null;
}

export const USERNAME_RULE = '3–30 characters: lowercase letters (a–z), numbers (0–9), underscore (_), or dot (.).';

export const EMAIL_RULE = 'Valid email address, up to 254 characters.';

export const PASSWORD_RULE =
    '8–128 characters with at least one lowercase letter, uppercase letter, number, and symbol (any character that is not a letter or number, including a space).';

export interface AccountDialogCopy {
    title: string;
    message: string;
    confirmLabel: string;
}

export function logoutAllDialogCopy(): AccountDialogCopy {
    return {
        title: 'Log out from all devices?',
        message: 'Every active session on all devices will be ended immediately and you will need to log in again.',
        confirmLabel: 'Log out all devices',
    };
}

export function deleteAccountDialogCopy(username: string): AccountDialogCopy {
    return {
        title: 'Delete account permanently?',
        message: `Permanently delete "${username}" and all expenses, categories, recurring rules, and sessions? This skips Trash and cannot be undone.`,
        confirmLabel: 'Delete account permanently',
    };
}

export type AccountConfirm = 'logout-all' | 'delete-account' | null;

export function accountDialogCopy(confirming: AccountConfirm, username: string): AccountDialogCopy | null {
    if (confirming === 'logout-all') {
        return logoutAllDialogCopy();
    }
    if (confirming === 'delete-account') {
        return deleteAccountDialogCopy(username);
    }
    return null;
}
