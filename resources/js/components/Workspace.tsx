import { Head, Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { SharedPageProps } from '../auth';
import { isCurrentNav, NAV_LINKS } from '../navigation';

export function Workspace({ title, children }: { title: string; children: ReactNode }) {
    const { url, props } = usePage();
    const shared = props as SharedPageProps;
    const user = shared.auth?.user ?? null;

    function logOut() {
        router.post('/logout');
    }

    return (
        <div className="app-shell">
            <Head title={title} />
            <header className="app-header">
                <Link href="/transactions" className="app-brand">
                    openDX
                </Link>
                <div className="flex flex-wrap items-center gap-4">
                    <nav aria-label="Main navigation" className="app-nav">
                        {NAV_LINKS.map(({ href, label }) => (
                            <Link
                                key={href}
                                href={href}
                                prefetch
                                aria-current={isCurrentNav(url, href) ? 'page' : undefined}
                                className="app-nav-link"
                            >
                                {label}
                            </Link>
                        ))}
                    </nav>
                    {user && (
                        <button type="button" className="btn" onClick={logOut}>
                            Log out ({user.username})
                        </button>
                    )}
                </div>
            </header>
            <main>
                <h1 className="page-title">{title}</h1>
                {shared.status && (
                    <div role="status" className="status-banner mb-6">
                        {shared.status}
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
