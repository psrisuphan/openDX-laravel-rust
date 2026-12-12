use laravel::http::UploadedFile;
use laravel::validation::invalid;

use super::{
    jpeg,
    model::{AttachmentRow, AttachmentView, MAX_UPLOAD_BYTES, ValidatedImage},
    storage,
};

/// Validates an uploaded receipt file before reading it into memory (`FR-AT-07`) and sanitizes its
/// JPEG stream, extracting real dimensions and stripping location metadata (`FR-AT-01`, `FR-AT-03`, `NFR-07`).
pub async fn validate_upload(file: &UploadedFile) -> laravel::Result<ValidatedImage> {
    if file.size() == 0 {
        invalid!(attachment => "Choose a valid JPEG image.");
    }
    if file.size() > MAX_UPLOAD_BYTES {
        invalid!(attachment => "Attachment must not exceed 2 MB.");
    }

    let bytes = file.bytes().await?;
    match jpeg::parse_and_strip(&bytes) {
        Ok(validated) => Ok(validated),
        Err(message) => invalid!(attachment => message),
    }
}

/// Converts a database attachment row into a view model carrying a 10-minute signed URL (`FR-AT-04`).
pub async fn build_view(row: AttachmentRow) -> laravel::Result<AttachmentView> {
    let url = storage::temporary_url(&row.blob_key).await?;
    Ok(AttachmentView {
        id: row.id,
        url,
        width: row.width,
        height: row.height,
        created_at: row.created_at,
    })
}
