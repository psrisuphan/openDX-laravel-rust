import { Head } from '@inertiajs/react';

interface Props {
    laravelVersion: string;
}

export default function Welcome({ laravelVersion }: Props) {
    return (
        <>
            <Head title="openDX" />
            <main className="mx-auto flex min-h-screen max-w-lg flex-col justify-center px-6">
                <h1 className="text-4xl font-semibold tracking-tight">openDX</h1>
                <p className="mt-2 text-base text-slate-600 dark:text-slate-300">Personal expense tracker</p>
                <p className="mt-6 text-sm text-slate-600 dark:text-slate-300">Laravel Rust {laravelVersion}</p>
            </main>
        </>
    );
}
