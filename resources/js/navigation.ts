import { router } from '@inertiajs/react';

export interface NavLink {
    href: string;
    label: string;
}

export const NAV_LINKS: NavLink[] = [
    { href: '/transactions', label: 'Transactions' },
    { href: '/summary', label: 'Summary' },
    { href: '/categories', label: 'Categories' },
    { href: '/trash', label: 'Trash' },
    { href: '/account', label: 'Account' },
];

/** True when the Inertia `url` (which may carry a query string or hash) is `href` or one of its sub-pages. */
export function isCurrentNav(url: string, href: string): boolean {
    const path = url.split(/[?#]/, 1)[0];
    return path === href || path.startsWith(`${href}/`);
}

/**
 * Main navigation links prefetch on hover, and Inertia keeps those responses for 30 s without
 * dropping them after a POST/PUT/DELETE. Flush them after every write so the next click shows
 * data that includes the change (e.g. a restored or new expense). Returns the unsubscribe function.
 */
export function flushPrefetchAfterMutations(): () => void {
    return router.on('finish', (event) => {
        if (event.detail.visit.method !== 'get') {
            router.flushAll();
        }
    });
}
