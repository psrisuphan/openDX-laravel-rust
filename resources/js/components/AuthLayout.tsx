import { Head, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';
import type { SharedPageProps } from '../auth';
import { useI18n } from '../i18n';

export function AuthLayout({ title, children }: { title: string; children: ReactNode }) {
    const { props } = usePage();
    const { translateServerMessage } = useI18n();
    const shared = props as SharedPageProps;

    return (
        <div className="auth-shell">
            <Head title={title} />
            <header className="mb-6">
                <p className="text-xl font-semibold">openDX</p>
                <h1 className="mt-2 text-2xl font-semibold tracking-tight">{title}</h1>
            </header>
            <main className="space-y-4">
                {shared.status && (
                    <div role="status" className="status-banner">
                        {translateServerMessage(shared.status)}
                    </div>
                )}
                {children}
            </main>
        </div>
    );
}
