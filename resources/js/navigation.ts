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
