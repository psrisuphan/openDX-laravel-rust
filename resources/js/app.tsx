import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { I18nProvider } from './i18n';
import { flushPrefetchAfterMutations } from './navigation';
import { initThemeSync } from './theme';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
    withApp: (app) => <I18nProvider>{app}</I18nProvider>,
});

if (typeof document !== 'undefined') {
    initThemeSync();
    flushPrefetchAfterMutations();
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
