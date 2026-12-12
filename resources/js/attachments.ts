import { type ChangeEvent, type RefObject, useEffect, useRef, useState } from 'react';
import { translate, useI18n, type Locale, type MessageKey } from './i18n';

export const MAX_ORIGINAL_BYTES = 15 * 1024 * 1024;
export const MAX_UPLOAD_BYTES = 2 * 1024 * 1024;
export const MAX_EDGE_PX = 1600;
export const JPEG_QUALITY_STEPS = [0.8, 0.7, 0.6] as const;

export const FILE_INPUT_ACCEPT = 'image/jpeg,image/png,image/webp,image/heic,image/heif';

const ACCEPTED_MIME_TYPES = new Set(['image/jpeg', 'image/png', 'image/webp', 'image/heic', 'image/heif']);
const ACCEPTED_EXTENSIONS = new Set(['jpg', 'jpeg', 'png', 'webp', 'heic', 'heif']);
const HEIC_MIME_TYPES = new Set(['image/heic', 'image/heif']);
const HEIC_EXTENSIONS = new Set(['heic', 'heif']);

/** Shown when the server rejects the request body before validation (HTTP 413 from LimitUploads). */
export const UPLOAD_TOO_LARGE_MESSAGE = 'Attachment must not exceed 2 MB.';

export function uploadTooLargeMessage(locale: Locale = 'en'): string {
    return translate(locale, 'validation.attachment.tooLarge');
}

export class AttachmentValidationError extends Error {
    readonly messageKey: MessageKey;

    constructor(messageKey: MessageKey, locale: Locale = 'en') {
        super(translate(locale, messageKey));
        this.name = 'AttachmentValidationError';
        this.messageKey = messageKey;
    }
}

/**
 * `onHttpException` handler for transaction form submits. A body over the route's upload limit is
 * rejected with a plain 413 page before Inertia validation runs, which Inertia would otherwise show in
 * an error dialog. Show it under the attachment field instead and stop Inertia's default handling.
 */
export function handleUploadTooLarge(
    response: { status: number },
    setAttachmentError: (message: string) => void,
    locale: Locale = 'en',
): false | undefined {
    if (response.status !== 413) {
        return undefined;
    }
    setAttachmentError(uploadTooLargeMessage(locale));
    return false;
}

export interface TransactionAttachment {
    id: string;
    url: string;
    width: number;
    height: number;
    created_at: string;
}

export interface AttachmentDimensions {
    width: number;
    height: number;
}

export interface PreparedAttachment extends AttachmentDimensions {
    file: File;
    size: number;
}

interface DecodedImageSource extends AttachmentDimensions {
    source: CanvasImageSource;
    cleanup: () => void;
}

function fileExtension(name: string): string {
    const dot = name.lastIndexOf('.');
    return dot === -1 ? '' : name.slice(dot + 1).toLowerCase();
}

export function isHeicFile(file: File): boolean {
    const mime = file.type.trim().toLowerCase();
    return HEIC_MIME_TYPES.has(mime) || HEIC_EXTENSIONS.has(fileExtension(file.name));
}

/**
 * Checks MIME type first whenever the browser supplies a concrete type so misnamed non-images
 * (e.g. PDF/GIF/SVG) fail fast, falling back to extension only when MIME is empty or generic
 * `application/octet-stream` (common for HEIC files picked from mobile Files apps).
 */
export function isSupportedImageFile(file: File): boolean {
    const mime = file.type.trim().toLowerCase();
    if (mime !== '' && mime !== 'application/octet-stream') {
        return ACCEPTED_MIME_TYPES.has(mime);
    }
    return ACCEPTED_EXTENSIONS.has(fileExtension(file.name));
}

export function fitWithinMaxEdge(width: number, height: number, maxEdge = MAX_EDGE_PX): AttachmentDimensions {
    if (width <= maxEdge && height <= maxEdge) {
        return { width, height };
    }
    const scale = maxEdge / Math.max(width, height);
    return {
        width: Math.max(1, Math.min(maxEdge, Math.round(width * scale))),
        height: Math.max(1, Math.min(maxEdge, Math.round(height * scale))),
    };
}

export function formatFileSize(bytes: number): string {
    if (bytes < 1024) {
        return `${bytes} B`;
    }
    if (bytes < 1024 * 1024) {
        return `${Math.round(bytes / 1024)} KB`;
    }
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function attachmentMetaLabel(width: number, height: number, size?: number): string {
    const dimensions = `${width} × ${height} px`;
    return size === undefined ? dimensions : `${dimensions} · ${formatFileSize(size)}`;
}

export function attachmentPickerLabel(hasExisting: boolean, hasSelected: boolean): string {
    if (hasSelected || hasExisting) {
        return 'Replace receipt image';
    }
    return 'Receipt photo (optional)';
}

async function loadHtmlImage(file: File): Promise<DecodedImageSource> {
    const objectUrl = URL.createObjectURL(file);
    try {
        const image = new Image();
        image.src = objectUrl;
        if (typeof image.decode === 'function') {
            await image.decode();
        } else {
            await new Promise<void>((resolve, reject) => {
                image.onload = () => resolve();
                image.onerror = () => reject(new Error('Image load failed'));
            });
        }
        if (image.naturalWidth === 0 || image.naturalHeight === 0) {
            throw new Error('Image has zero dimensions');
        }
        return {
            source: image,
            width: image.naturalWidth,
            height: image.naturalHeight,
            cleanup: () => URL.revokeObjectURL(objectUrl),
        };
    } catch (error) {
        URL.revokeObjectURL(objectUrl);
        throw error;
    }
}

async function decodeImageSource(file: File): Promise<DecodedImageSource> {
    if (typeof createImageBitmap === 'function') {
        try {
            const bitmap = await createImageBitmap(file);
            if (bitmap.width > 0 && bitmap.height > 0) {
                return {
                    source: bitmap,
                    width: bitmap.width,
                    height: bitmap.height,
                    cleanup: () => bitmap.close(),
                };
            }
            bitmap.close();
        } catch {
            // Fall back to HTMLImageElement, which handles HEIC on Safari more reliably.
        }
    }

    return loadHtmlImage(file);
}

function canvasToJpegBlob(canvas: HTMLCanvasElement, quality: number): Promise<Blob | null> {
    return new Promise((resolve) => {
        canvas.toBlob((blob) => resolve(blob), 'image/jpeg', quality);
    });
}

/**
 * Validates, resizes to at most 1600 px on the longest edge, converts to ~80% JPEG, and strips
 * EXIF/GPS metadata via canvas re-encoding before upload (FR-AT-01, FR-AT-03, FR-AT-07, NFR-07).
 */
export async function prepareAttachmentImage(file: File, locale: Locale = 'en'): Promise<PreparedAttachment> {
    if (file.size === 0) {
        throw new AttachmentValidationError('validation.attachment.empty', locale);
    }
    if (file.size > MAX_ORIGINAL_BYTES) {
        throw new AttachmentValidationError('validation.attachment.originalTooLarge', locale);
    }
    if (!isSupportedImageFile(file)) {
        throw new AttachmentValidationError('validation.attachment.unsupportedType', locale);
    }

    let decoded: DecodedImageSource;
    try {
        decoded = await decodeImageSource(file);
    } catch {
        if (isHeicFile(file)) {
            throw new AttachmentValidationError('validation.attachment.heicUnsupported', locale);
        }
        throw new AttachmentValidationError('validation.attachment.unreadable', locale);
    }

    const canvas = document.createElement('canvas');
    try {
        const target = fitWithinMaxEdge(decoded.width, decoded.height, MAX_EDGE_PX);
        canvas.width = target.width;
        canvas.height = target.height;

        const ctx = canvas.getContext('2d');
        if (!ctx) {
            throw new AttachmentValidationError('validation.attachment.optimizeFailed', locale);
        }

        // Fill white so transparent PNG/WebP areas stay light instead of turning black in JPEG.
        ctx.fillStyle = '#ffffff';
        ctx.fillRect(0, 0, target.width, target.height);
        ctx.imageSmoothingEnabled = true;
        ctx.imageSmoothingQuality = 'high';
        ctx.drawImage(decoded.source, 0, 0, target.width, target.height);

        let blob: Blob | null = null;
        for (const quality of JPEG_QUALITY_STEPS) {
            blob = await canvasToJpegBlob(canvas, quality);
            if (!blob) {
                throw new AttachmentValidationError('validation.attachment.optimizeRetry', locale);
            }
            if (blob.size <= MAX_UPLOAD_BYTES) {
                break;
            }
        }

        if (!blob) {
            throw new AttachmentValidationError('validation.attachment.optimizeRetry', locale);
        }
        if (blob.size > MAX_UPLOAD_BYTES) {
            throw new AttachmentValidationError('validation.attachment.resizedTooLarge', locale);
        }

        return {
            file: new File([blob], 'receipt.jpg', { type: 'image/jpeg' }),
            width: target.width,
            height: target.height,
            size: blob.size,
        };
    } finally {
        decoded.cleanup();
        // Release the canvas backing store promptly on mobile Safari.
        canvas.width = 0;
        canvas.height = 0;
    }
}

export interface UseAttachmentFieldOptions {
    existingAttachment: TransactionAttachment | null;
    removeAttachment: boolean;
    serverError?: string;
    onSelectFile: (file: File | null) => void;
    onToggleRemove: (remove: boolean) => void;
    onClearServerError: () => void;
}

export interface AttachmentFieldController {
    inputRef: RefObject<HTMLInputElement | null>;
    pickerLabel: string;
    compressing: boolean;
    clientError: string | null;
    displayedError: string | undefined;
    existingAttachment: TransactionAttachment | null;
    showExisting: boolean;
    showRemovedNotice: boolean;
    showNewPreview: boolean;
    previewUrl: string | null;
    previewMetaLabel: string;
    existingMetaLabel: string;
    handleInputChange: (event: ChangeEvent<HTMLInputElement>) => void;
    clearSelected: () => void;
    markRemove: () => void;
    undoRemove: () => void;
    dismissClientError: () => void;
}

export function useAttachmentField({
    existingAttachment,
    removeAttachment,
    serverError,
    onSelectFile,
    onToggleRemove,
    onClearServerError,
}: UseAttachmentFieldOptions): AttachmentFieldController {
    const { locale, t } = useI18n();
    const inputRef = useRef<HTMLInputElement>(null);
    const selectionIdRef = useRef(0);
    const [previewUrl, setPreviewUrl] = useState<string | null>(null);
    const [selectedMeta, setSelectedMeta] = useState<{ width: number; height: number; size: number } | null>(null);
    const [compressing, setCompressing] = useState(false);
    const [clientErrorKey, setClientErrorKey] = useState<MessageKey | null>(null);
    const [clientErrorFallback, setClientErrorFallback] = useState<string | null>(null);
    const clientError = clientErrorKey ? t(clientErrorKey) : clientErrorFallback;

    useEffect(() => {
        return () => {
            if (previewUrl) {
                URL.revokeObjectURL(previewUrl);
            }
        };
    }, [previewUrl]);

    function resetFileInput() {
        if (inputRef.current) {
            inputRef.current.value = '';
        }
    }

    function replacePreview(nextUrl: string | null) {
        setPreviewUrl((current) => {
            if (current) {
                URL.revokeObjectURL(current);
            }
            return nextUrl;
        });
    }

    async function handleFilePicked(file: File | null) {
        // Some browsers fire `change` with an empty FileList when the picker is cancelled. That is
        // not a new selection: leave any in-flight optimisation alone so it can still finish and
        // clear `compressing` (otherwise Submit would stay disabled).
        if (!file) {
            return;
        }

        selectionIdRef.current += 1;
        const selectionId = selectionIdRef.current;
        onClearServerError();

        setClientErrorKey(null);
        setClientErrorFallback(null);
        setCompressing(true);
        try {
            const prepared = await prepareAttachmentImage(file, locale);
            if (selectionIdRef.current !== selectionId) {
                return;
            }
            replacePreview(URL.createObjectURL(prepared.file));
            setSelectedMeta({ width: prepared.width, height: prepared.height, size: prepared.size });
            onToggleRemove(false);
            onSelectFile(prepared.file);
        } catch (error) {
            if (selectionIdRef.current !== selectionId) {
                return;
            }
            resetFileInput();
            replacePreview(null);
            setSelectedMeta(null);
            onSelectFile(null);
            if (error instanceof AttachmentValidationError) {
                setClientErrorKey(error.messageKey);
                setClientErrorFallback(null);
            } else if (error instanceof Error && error.message) {
                setClientErrorKey(null);
                setClientErrorFallback(error.message);
            } else {
                setClientErrorKey('validation.attachment.processFailed');
                setClientErrorFallback(null);
            }
        } finally {
            if (selectionIdRef.current === selectionId) {
                setCompressing(false);
            }
        }
    }

    function handleInputChange(event: ChangeEvent<HTMLInputElement>) {
        const picked = event.target.files?.[0] ?? null;
        void handleFilePicked(picked);
    }

    function clearClientError() {
        setClientErrorKey(null);
        setClientErrorFallback(null);
    }

    function clearSelected() {
        selectionIdRef.current += 1;
        setCompressing(false);
        clearClientError();
        resetFileInput();
        replacePreview(null);
        setSelectedMeta(null);
        onSelectFile(null);
        onClearServerError();
    }

    function markRemove() {
        selectionIdRef.current += 1;
        setCompressing(false);
        clearClientError();
        resetFileInput();
        replacePreview(null);
        setSelectedMeta(null);
        onSelectFile(null);
        onToggleRemove(true);
        onClearServerError();
    }

    function undoRemove() {
        onToggleRemove(false);
        onClearServerError();
    }

    function dismissClientError() {
        clearClientError();
        resetFileInput();
    }

    const showNewPreview = previewUrl !== null && selectedMeta !== null;
    const showExisting = !showNewPreview && existingAttachment !== null && !removeAttachment;
    const showRemovedNotice = !showNewPreview && existingAttachment !== null && removeAttachment;

    return {
        inputRef,
        pickerLabel: attachmentPickerLabel(existingAttachment !== null, showNewPreview),
        compressing,
        clientError,
        displayedError: clientError ?? serverError,
        existingAttachment,
        showExisting,
        showRemovedNotice,
        showNewPreview,
        previewUrl,
        previewMetaLabel: selectedMeta
            ? attachmentMetaLabel(selectedMeta.width, selectedMeta.height, selectedMeta.size)
            : '',
        existingMetaLabel: existingAttachment
            ? attachmentMetaLabel(existingAttachment.width, existingAttachment.height)
            : '',
        handleInputChange,
        clearSelected,
        markRemove,
        undoRemove,
        dismissClientError,
    };
}
