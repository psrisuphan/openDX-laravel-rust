use laravel::{db, str::Uuid};
use serde::Serialize;

/// Maximum accepted resized attachment size on the server (2 MiB, FR-AT-07).
pub const MAX_UPLOAD_BYTES: u64 = 2 * 1024 * 1024;

/// Maximum image width or height accepted after client-side resizing (FR-AT-03).
pub const MAX_EDGE_PX: u16 = 1600;

/// Lifetime of signed attachment URLs in minutes (FR-AT-04).
pub const SIGNED_URL_TTL_MINUTES: i64 = 10;

/// Database projection of a row in `attachments`.
#[derive(Debug, Clone, db::FromRow)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub transaction_id: Uuid,
    pub blob_key: String,
    pub width: i32,
    pub height: i32,
    pub created_at: String,
}

/// Serialized attachment sent in Inertia props for `SCR-05` / `SCR-06`.
/// Never exposes the internal storage `blob_key`.
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentView {
    pub id: Uuid,
    pub url: String,
    pub width: i32,
    pub height: i32,
    pub created_at: String,
}

/// Sanitized JPEG bytes and dimensions extracted from the actual image header.
#[derive(Debug, Clone)]
pub struct ValidatedImage {
    pub bytes: Vec<u8>,
    pub width: i32,
    pub height: i32,
}
