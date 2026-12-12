import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { flushPrefetchAfterMutations } from './navigation';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

if (typeof document !== 'undefined') {
    flushPrefetchAfterMutations();
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
