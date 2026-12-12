import { router } from '@inertiajs/react';

export interface NavLink {
    href: string;
    label: string;
    prefetch?: boolean;
    showUnreadBadge?: boolean;
}

export const NAV_LINKS: NavLink[] = [
    { href: '/transactions', label: 'Transactions', prefetch: true },
    { href: '/summary', label: 'Summary', prefetch: true },
    { href: '/recurring', label: 'Recurring', prefetch: true },
    // Do not prefetch /notifications: opening it marks notifications as seen (FR-NT-03).
    { href: '/notifications', label: 'Notifications', prefetch: false, showUnreadBadge: true },
    { href: '/categories', label: 'Categories', prefetch: true },
    { href: '/trash', label: 'Trash', prefetch: true },
    { href: '/settings', label: 'Settings', prefetch: true },
    { href: '/account', label: 'Account', prefetch: true },
];

/** True when the Inertia `url` (which may carry a query string or hash) is `href` or one of its sub-pages. */
export function isCurrentNav(url: string, href: string): boolean {
    const path = url.split(/[?#]/, 1)[0];
    return path === href || path.startsWith(`${href}/`);
}

/**
 * True when a finished visit changed server state in a way that invalidates prefetched nav pages:
 * any non-GET mutation, or opening `/notifications` (which marks notifications seen and resets
 * `unreadNotificationsCount` to 0, FR-NT-03).
 */
export function shouldFlushPrefetchCache(method: string, pathname: string): boolean {
    return method !== 'get' || isCurrentNav(pathname, '/notifications');
}

/**
 * Main navigation links prefetch on hover, and Inertia keeps those responses for 30 s without
 * dropping them after a POST/PUT/DELETE or after `/notifications` marks items seen. Flush them so
 * subsequent clicks never restore stale lists or a stale unread badge.
 */
export function flushPrefetchAfterMutations(): () => void {
    return router.on('finish', (event) => {
        if (shouldFlushPrefetchCache(event.detail.visit.method, event.detail.visit.url.pathname)) {
            router.flushAll();
        }
    });
}
