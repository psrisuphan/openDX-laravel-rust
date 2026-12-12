import { Head, Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { SharedPageProps } from '../auth';
import { useI18n } from '../i18n';
import { isCurrentNav, NAV_LINKS } from '../navigation';
import { notificationsBadgeLabel } from '../notifications';

export function Workspace({ title, children }: { title: string; children: ReactNode }) {
    const { url, props } = usePage();
    const { translateServerMessage } = useI18n();
    const shared = props as SharedPageProps;
    const user = shared.auth?.user ?? null;
    const unreadBadge = notificationsBadgeLabel(shared.unreadNotificationsCount);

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
                        {NAV_LINKS.map(({ href, label, prefetch, showUnreadBadge }) => (
                            <Link
                                key={href}
                                href={href}
                                prefetch={prefetch}
                                aria-current={isCurrentNav(url, href) ? 'page' : undefined}
                                className="app-nav-link"
                            >
                                <span>{label}</span>
                                {showUnreadBadge && unreadBadge && (
                                    <span className="nav-badge" aria-label={`${unreadBadge} unread notifications`}>
                                        {unreadBadge}
                                    </span>
                                )}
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
                        {translateServerMessage(shared.status)}
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
