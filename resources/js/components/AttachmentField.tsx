import { FILE_INPUT_ACCEPT, type AttachmentFieldController } from '../attachments';
import { FieldError } from './FormControls';

interface Props {
    controller: AttachmentFieldController;
    disabled?: boolean;
}

export function AttachmentField({ controller, disabled = false }: Props) {
    return (
        <div className="space-y-3">
            <div>
                <label className="field-label">
                    {controller.pickerLabel}
                    <input
                        ref={controller.inputRef}
                        type="file"
                        accept={FILE_INPUT_ACCEPT}
                        className="file-input"
                        disabled={disabled || controller.compressing}
                        onChange={controller.handleInputChange}
                    />
                </label>
                <p className="muted-text mt-1">
                    JPEG, PNG, WebP, or HEIC up to 15 MB. Resized to max 1600 px JPEG with GPS metadata removed.
                </p>
            </div>

            {controller.compressing && (
                <p role="status" className="muted-text">
                    Optimizing image…
                </p>
            )}

            {controller.displayedError && (
                <div className="flex flex-wrap items-center justify-between gap-2">
                    <FieldError message={controller.displayedError} />
                    {controller.clientError && (
                        <button type="button" className="btn" onClick={controller.dismissClientError}>
                            Dismiss
                        </button>
                    )}
                </div>
            )}

            {controller.showNewPreview && controller.previewUrl && (
                <div className="attachment-frame space-y-3">
                    <img src={controller.previewUrl} alt="Selected receipt preview" className="attachment-preview" />
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="muted-text">Ready to upload · {controller.previewMetaLabel}</p>
                        <button type="button" className="btn" disabled={disabled} onClick={controller.clearSelected}>
                            Cancel new image
                        </button>
                    </div>
                </div>
            )}

            {controller.showExisting && controller.existingAttachment && (
                <div className="attachment-frame space-y-3">
                    <img
                        src={controller.existingAttachment.url}
                        alt="Current receipt"
                        width={controller.existingAttachment.width}
                        height={controller.existingAttachment.height}
                        className="attachment-preview"
                    />
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="muted-text">Current receipt · {controller.existingMetaLabel}</p>
                        <button
                            type="button"
                            className="btn-danger"
                            disabled={disabled}
                            onClick={controller.markRemove}
                        >
                            Remove receipt
                        </button>
                    </div>
                </div>
            )}

            {controller.showRemovedNotice && (
                <div className="alert-banner flex flex-wrap items-center justify-between gap-3">
                    <span>Current receipt will be removed when you save.</span>
                    <button type="button" className="btn" disabled={disabled} onClick={controller.undoRemove}>
                        Keep receipt
                    </button>
                </div>
            )}
        </div>
    );
}
