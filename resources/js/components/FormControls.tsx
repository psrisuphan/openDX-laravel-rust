import { useI18n } from '../i18n';

export function FieldError({ message }: { message?: string }) {
    const { translateServerMessage } = useI18n();
    return message ? (
        <p role="alert" className="field-error">
            {translateServerMessage(message)}
        </p>
    ) : null;
}

export function ConfirmDialog({
    open,
    title,
    message,
    confirmLabel,
    cancelLabel = 'Cancel',
    busy = false,
    onConfirm,
    onCancel,
}: {
    open: boolean;
    title: string;
    message: string;
    confirmLabel: string;
    cancelLabel?: string;
    busy?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
}) {
    if (!open) {
        return null;
    }

    return (
        <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="confirm-dialog-title"
            className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4"
        >
            <div className="card w-full max-w-md space-y-4">
                <h2 id="confirm-dialog-title" className="text-lg font-semibold">
                    {title}
                </h2>
                <p className="text-sm">{message}</p>
                <div className="flex flex-wrap justify-end gap-3">
                    <button type="button" className="btn" disabled={busy} onClick={onCancel}>
                        {cancelLabel}
                    </button>
                    <button type="button" className="btn-danger" disabled={busy} onClick={onConfirm}>
                        {confirmLabel}
                    </button>
                </div>
            </div>
        </div>
    );
}
