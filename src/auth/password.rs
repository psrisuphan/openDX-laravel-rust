use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use hmac::digest::OutputSizeUser;
use hmac::{EagerHash, Hmac, KeyInit, Mac};
use laravel::hash::PasswordHash;
use rand::TryRng as _;
use rand::rngs::SysRng;
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use subtle::ConstantTimeEq as _;

/// ASP.NET Core Identity v3 hash format marker (`0x01`).
const FORMAT_MARKER_V3: u8 = 0x01;
const HEADER_LEN: usize = 13;

/// `Microsoft.AspNetCore.Cryptography.KeyDerivation.KeyDerivationPrf` discriminants.
const PRF_HMAC_SHA1: u32 = 0;
const PRF_HMAC_SHA256: u32 = 1;
const PRF_HMAC_SHA512: u32 = 2;

/// Current ASP.NET Core Identity v3 defaults (.NET 8+): HMACSHA512, 100,000 iterations, 128-bit salt, 256-bit subkey.
const DEFAULT_PRF: u32 = PRF_HMAC_SHA512;
const DEFAULT_ITERATIONS: u32 = 100_000;
const DEFAULT_SALT_LEN: usize = 16;
const DEFAULT_SUBKEY_LEN: usize = 32;

/// Guard bounds when verifying untrusted/corrupted hashes from storage.
const MIN_SALT_LEN: usize = 8;
const MIN_SUBKEY_LEN: usize = 16;
const MAX_SUBKEY_LEN: usize = 128;
const MAX_ITERATIONS: u32 = 5_000_000;

/// Pre-computed dummy v3 hash (HMACSHA512, 100,000 iterations) used to equalize timing
/// when a username is missing or an account is locked.
const DUMMY_HASH: &str = "AQAAAAIAAYagAAAAEAECAwQFBgcICQoLDA0ODxB6JKGNVJxfEcKTICFbIX+TaCe5F20ruRA7pKZd/1c/wA==";

/// Hashes a password in ASP.NET Core Identity v3 PBKDF2 format on Tokio's blocking pool.
pub async fn hash_password(password: String) -> laravel::Result<PasswordHash> {
    tokio::task::spawn_blocking(move || hash_password_sync(&password))
        .await
        .map_err(|error| laravel::Error::msg(format!("password hashing task failed: {error}")))?
}

/// Verifies a plaintext password against a stored ASP.NET Core Identity v3 PBKDF2 hash
/// on Tokio's blocking pool.
pub async fn verify_password(password: String, stored: PasswordHash) -> bool {
    tokio::task::spawn_blocking(move || verify_password_sync(&password, stored.as_str()))
        .await
        .unwrap_or(false)
}

/// Runs a full-cost PBKDF2 verification against a dummy hash so missing/locked accounts
/// take comparable time to wrong-password checks (mitigating username enumeration).
pub async fn dummy_verify(password: String) {
    let _ = tokio::task::spawn_blocking(move || verify_password_sync(&password, DUMMY_HASH)).await;
}

pub fn hash_password_sync(password: &str) -> laravel::Result<PasswordHash> {
    let mut salt = [0u8; DEFAULT_SALT_LEN];
    SysRng
        .try_fill_bytes(&mut salt)
        .map_err(|error| laravel::Error::msg(format!("failed to generate password salt: {error}")))?;

    let mut subkey = [0u8; DEFAULT_SUBKEY_LEN];
    pbkdf2_hmac::<Sha512>(password.as_bytes(), &salt, DEFAULT_ITERATIONS, &mut subkey);

    let mut payload = Vec::with_capacity(HEADER_LEN + DEFAULT_SALT_LEN + DEFAULT_SUBKEY_LEN);
    payload.push(FORMAT_MARKER_V3);
    payload.extend_from_slice(&DEFAULT_PRF.to_be_bytes());
    payload.extend_from_slice(&DEFAULT_ITERATIONS.to_be_bytes());
    payload.extend_from_slice(&(DEFAULT_SALT_LEN as u32).to_be_bytes());
    payload.extend_from_slice(&salt);
    payload.extend_from_slice(&subkey);

    Ok(PasswordHash::from(STANDARD.encode(payload)))
}

pub fn verify_password_sync(password: &str, encoded: &str) -> bool {
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return false;
    };
    if bytes.len() < HEADER_LEN || bytes[0] != FORMAT_MARKER_V3 {
        return false;
    }

    let prf = u32::from_be_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
    let iterations = u32::from_be_bytes([bytes[5], bytes[6], bytes[7], bytes[8]]);
    let salt_len = u32::from_be_bytes([bytes[9], bytes[10], bytes[11], bytes[12]]) as usize;

    if iterations == 0 || iterations > MAX_ITERATIONS || salt_len < MIN_SALT_LEN {
        return false;
    }
    let Some(subkey_start) = HEADER_LEN.checked_add(salt_len) else {
        return false;
    };
    if subkey_start >= bytes.len() {
        return false;
    }

    let salt = &bytes[HEADER_LEN..subkey_start];
    let expected = &bytes[subkey_start..];
    if !(MIN_SUBKEY_LEN..=MAX_SUBKEY_LEN).contains(&expected.len()) {
        return false;
    }

    let mut derived = vec![0u8; expected.len()];
    match prf {
        PRF_HMAC_SHA1 => pbkdf2_hmac::<Sha1>(password.as_bytes(), salt, iterations, &mut derived),
        PRF_HMAC_SHA256 => pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, iterations, &mut derived),
        PRF_HMAC_SHA512 => pbkdf2_hmac::<Sha512>(password.as_bytes(), salt, iterations, &mut derived),
        _ => return false,
    }

    bool::from(derived.ct_eq(expected))
}

/// RFC 2898 PBKDF2-HMAC over any `EagerHash` digest (SHA-1, SHA-256, SHA-512).
fn pbkdf2_hmac<D: EagerHash>(password: &[u8], salt: &[u8], iterations: u32, out: &mut [u8]) {
    let base = Hmac::<D>::new_from_slice(password).expect("HMAC accepts keys of any length");

    for (index, chunk) in out.chunks_mut(<Hmac<D> as OutputSizeUser>::output_size()).enumerate() {
        let block_num = u32::try_from(index + 1).expect("derived key length exceeds PBKDF2 block limit");

        let mut mac = base.clone();
        mac.update(salt);
        mac.update(&block_num.to_be_bytes());
        let mut u = mac.finalize().into_bytes();
        let mut acc = u.clone();

        for _ in 1..iterations {
            let mut next = base.clone();
            next.update(&u);
            u = next.finalize().into_bytes();
            for (dst, src) in acc.iter_mut().zip(u.iter()) {
                *dst ^= *src;
            }
        }

        chunk.copy_from_slice(&acc[..chunk.len()]);
    }
}

#[cfg(test)]
mod tests {
    use super::{hash_password_sync, pbkdf2_hmac, verify_password_sync};
    use sha1::Sha1;

    #[test]
    fn rfc_6070_pbkdf2_hmac_sha1_vectors() {
        let mut out = [0u8; 20];
        pbkdf2_hmac::<Sha1>(b"password", b"salt", 1, &mut out);
        assert_eq!(
            out,
            [
                0x0c, 0x60, 0xc8, 0x0f, 0x96, 0x1f, 0x0e, 0x71, 0xf3, 0xa9, 0xb5, 0x24, 0xaf, 0x60, 0x12, 0x06, 0x2f,
                0xe0, 0x37, 0xa6,
            ]
        );

        pbkdf2_hmac::<Sha1>(b"password", b"salt", 2, &mut out);
        assert_eq!(
            out,
            [
                0xea, 0x6c, 0x01, 0x4d, 0xc7, 0x2d, 0x6f, 0x8c, 0xcd, 0x1e, 0xd9, 0x2a, 0xce, 0x1d, 0x41, 0xf0, 0xd8,
                0xde, 0x89, 0x57,
            ]
        );

        let mut out25 = [0u8; 25];
        pbkdf2_hmac::<Sha1>(
            b"passwordPASSWORDpassword",
            b"saltSALTsaltSALTsaltSALTsaltSALTsalt",
            4096,
            &mut out25,
        );
        assert_eq!(
            out25,
            [
                0x3d, 0x2e, 0xec, 0x4f, 0xe4, 0x1c, 0x84, 0x9b, 0x80, 0xc8, 0xd8, 0x36, 0x62, 0xc0, 0xe4, 0x4a, 0x8b,
                0x29, 0x1a, 0x96, 0x4c, 0xf2, 0xf0, 0x70, 0x38,
            ]
        );
    }

    #[test]
    fn verifies_aspnet_core_identity_v3_hashes_across_all_prfs() {
        // Generated with ASP.NET Core Identity v3 binary format (0x01 || prf || iters || salt_len || salt || dk)
        let sha1 = "AQAAAAAAAAPoAAAAEAECAwQFBgcICQoLDA0ODxAzJ1Hx5D17q9FU64pPQSuudS+8poQptGps/LU/X4SjtA==";
        let sha256 = "AQAAAAEAACcQAAAAEAECAwQFBgcICQoLDA0ODxBdFaO+QZu9evN870Zff1wOfRUa5VANDOvH6cPiJHI4gw==";
        let sha512 = "AQAAAAIAAYagAAAAEAECAwQFBgcICQoLDA0ODxB6JKGNVJxfEcKTICFbIX+TaCe5F20ruRA7pKZd/1c/wA==";

        assert!(verify_password_sync("P@ssw0rd!", sha1));
        assert!(verify_password_sync("P@ssw0rd!", sha256));
        assert!(verify_password_sync("P@ssw0rd!", sha512));
        assert!(!verify_password_sync("WrongP@ss1!", sha512));
    }

    #[test]
    fn hashes_and_verifies_passwords_longer_than_72_bytes() {
        let thai_pw = "รหัสผ่านยาวมากทดสอบภาษาไทยเกิน72ไบต์Ab1!";
        assert!(thai_pw.len() > 72);

        let vector = "AQAAAAIAAAPoAAAAEAECAwQFBgcICQoLDA0ODxAKkr1CgJTDWAh5msYkcLZ1pkD885wBCfgkW1hpZCrQdg==";
        assert!(verify_password_sync(thai_pw, vector));

        let freshly_hashed = hash_password_sync(thai_pw).expect("hashing should succeed");
        assert!(verify_password_sync(thai_pw, freshly_hashed.as_str()));
        assert!(!verify_password_sync(
            "รหัสผ่านยาวมากทดสอบภาษาไทยเกิน72ไบต์Ab1?",
            freshly_hashed.as_str()
        ));
    }

    #[test]
    fn rejects_malformed_and_unsupported_hashes() {
        assert!(!verify_password_sync("P@ssw0rd!", ""));
        assert!(!verify_password_sync("P@ssw0rd!", "not-base64!!!"));
        assert!(!verify_password_sync("P@ssw0rd!", "$2y$12$invalidbcrypt"));
        assert!(!verify_password_sync("P@ssw0rd!", "disabled"));
    }
}
