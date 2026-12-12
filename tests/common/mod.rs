use app::auth::{model::User, service};
use laravel::db;
use laravel::str::Uuid;

pub const TEST_PASSWORD: &str = "ValidPassword1!";

pub async fn create_test_user(prefix: &str) -> User {
    // The last 12 hex digits of a UUID v7 are random; the first 12 are only the millisecond timestamp.
    let simple = laravel::str::uuid7().simple().to_string();
    let suffix = simple[simple.len() - 12..].to_owned();
    let username = format!("{prefix}_{suffix}");
    let email = format!("{prefix}.{suffix}@example.com");
    service::register(&username, &email, TEST_PASSWORD, TEST_PASSWORD)
        .await
        .expect("test user registration should succeed")
}

pub async fn cleanup_user(user_id: Uuid) {
    db::query!("DELETE FROM users WHERE id = {user_id}")
        .delete()
        .await
        .unwrap();
}

#[allow(dead_code)]
pub fn jpeg_segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 2).expect("segment fits in u16");
    let mut out = Vec::with_capacity(payload.len() + 4);
    out.push(0xFF);
    out.push(marker);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[allow(dead_code)]
pub fn build_test_jpeg(width: u16, height: u16, extra_segments: &[Vec<u8>]) -> Vec<u8> {
    let mut sof = vec![8];
    sof.extend_from_slice(&height.to_be_bytes());
    sof.extend_from_slice(&width.to_be_bytes());
    sof.push(3);
    for id in 1..=3u8 {
        sof.extend_from_slice(&[id, 0x11, 0x00]);
    }

    let mut sos = vec![3];
    for id in 1..=3u8 {
        sos.extend_from_slice(&[id, 0x00]);
    }
    sos.extend_from_slice(&[0x00, 0x3F, 0x00]);

    let mut bytes = vec![0xFF, 0xD8];
    bytes.extend_from_slice(&jpeg_segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00"));
    for extra in extra_segments {
        bytes.extend_from_slice(extra);
    }
    bytes.extend_from_slice(&jpeg_segment(0xDB, &[0x00; 65]));
    bytes.extend_from_slice(&jpeg_segment(0xC0, &sof));
    bytes.extend_from_slice(&jpeg_segment(0xC4, &[0x00, 0x01, 0x02]));
    bytes.extend_from_slice(&jpeg_segment(0xDA, &sos));
    bytes.extend_from_slice(&[0x12, 0x34, 0xFF, 0x00, 0x56, 0x78]);
    bytes.extend_from_slice(&[0xFF, 0xD9]);
    bytes
}
