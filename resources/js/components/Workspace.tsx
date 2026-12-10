import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

const NAV_LINKS = [
    { href: '/transactions', label: 'Transactions' },
    { href: '/categories', label: 'Categories' },
    { href: '/trash', label: 'Trash' },
];

export function Workspace({ title, children }: { title: string; children: ReactNode }) {
    const { url } = usePage();

    return (
        <div className="app-shell">
            <Head title={title} />
            <header className="app-header">
                <Link href="/transactions" className="app-brand">
                    openDX
                </Link>
                <nav aria-label="Main navigation" className="app-nav">
                    {NAV_LINKS.map(({ href, label }) => (
                        <Link
                            key={href}
                            href={href}
                            aria-current={url === href || url.startsWith(`${href}/`) ? 'page' : undefined}
                            className="app-nav-link"
                        >
                            {label}
                        </Link>
                    ))}
                </nav>
            </header>
            <main>
                <h1 className="page-title">{title}</h1>
                {children}
            </main>
        </div>
    );
}
