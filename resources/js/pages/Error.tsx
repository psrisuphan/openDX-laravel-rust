import { useI18n } from '../i18n';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    const { translateServerMessage } = useI18n();

    return (
        <>
            <div className="flex min-h-screen items-center justify-center bg-white px-6 text-[#1b1b18] dark:bg-slate-950 dark:text-white">
                <main className="flex items-center gap-4 text-[#706f6c] dark:text-slate-400">
                    <span className="border-r border-[#1b1b18]/10 pr-4 text-lg font-medium text-[#1b1b18] dark:border-slate-700 dark:text-white">
                        {error.status}
                    </span>
                    <p className="text-sm">{translateServerMessage(error.message)}</p>
                </main>
            </div>
        </>
    );
}
