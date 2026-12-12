use laravel::config::app::Environment;
use laravel::config::filesystems::{DiskConfig, Filesystems};
use laravel::storage::{self, Disk};
use laravel::str::Uuid;
use laravel::stream::{self, StreamExt};
use laravel::time::ToSpan;

use super::model::SIGNED_URL_TTL_MINUTES;

/// Maximum storage deletes in flight when removing many receipts at once.
const DELETE_CONCURRENCY: usize = 8;

/// Generates an unguessable `{user_id}/{random_id}.jpg` key shared with the .NET edition
/// (`shared-database.md` §4, `data-model.md`). The `.jpg` suffix ensures S3 stores the object
/// with `Content-Type: image/jpeg`.
pub fn new_blob_key(user_id: Uuid) -> String {
    format!("{user_id}/{}.jpg", laravel::str::uuid())
}

/// Enforces `NFR-07` (receipts are never stored on a public disk or served via a public URL) and
/// the production S3 requirement (scale-to-zero containers have ephemeral local storage and share
/// one private S3-compatible bucket with the .NET edition).
pub fn validate_disk_config(filesystems: &Filesystems, is_production: bool) -> Result<(), String> {
    let mut visiting = Vec::new();
    validate_named_disk(filesystems, &filesystems.default, is_production, &mut visiting)
}

fn validate_named_disk<'a>(
    filesystems: &'a Filesystems,
    name: &'a str,
    require_s3: bool,
    visiting: &mut Vec<&'a str>,
) -> Result<(), String> {
    if visiting.contains(&name) {
        return Err(format!("attachment storage disk `{name}` has a cyclic configuration"));
    }
    let Some(disk) = filesystems.disks.get(name) else {
        return Err(format!("attachment storage disk `{name}` is not configured"));
    };

    match disk {
        DiskConfig::Local(local) => {
            if local.public {
                return Err(format!("attachment storage disk `{name}` must be private (NFR-07)"));
            }
            if require_s3 {
                return Err(
                    "production requires a private S3-compatible attachments disk (FILESYSTEM_DISK=s3)".to_owned(),
                );
            }
            Ok(())
        }
        DiskConfig::S3(s3) => {
            if s3.public_url.is_some() {
                return Err(format!(
                    "attachment storage disk `{name}` must remain private (leave AWS_URL unset, NFR-07)"
                ));
            }
            Ok(())
        }
        DiskConfig::LaravelCloud(cloud) => {
            if cloud.public_url.is_some() {
                return Err(format!("attachment storage disk `{name}` must remain private (NFR-07)"));
            }
            if require_s3 {
                return Err(
                    "production requires a private S3-compatible attachments disk (FILESYSTEM_DISK=s3)".to_owned(),
                );
            }
            Ok(())
        }
        DiskConfig::ReadThrough(read_through) => {
            visiting.push(name);
            let result = validate_named_disk(filesystems, &read_through.primary, require_s3, visiting)
                .and_then(|()| validate_named_disk(filesystems, &read_through.fallback, false, visiting));
            visiting.pop();
            result
        }
    }
}

fn disk() -> laravel::Result<Disk> {
    let config = laravel::config();
    let is_production = config.app.env == Environment::Production;
    validate_disk_config(&config.filesystems, is_production).map_err(laravel::Error::msg)?;
    storage::default_disk()
}

pub async fn put_jpeg(blob_key: &str, bytes: Vec<u8>) -> laravel::Result<()> {
    disk()?.put(blob_key, bytes).await
}

pub async fn temporary_url(blob_key: &str) -> laravel::Result<String> {
    disk()?.temporary_url(blob_key, SIGNED_URL_TTL_MINUTES.minutes()).await
}

pub async fn delete_best_effort(blob_key: &str) {
    let result = match disk() {
        Ok(disk) => disk.delete(blob_key).await,
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        tracing::warn!(blob_key = %blob_key, %error, "failed to delete attachment object");
    }
}

pub async fn delete_many_best_effort(blob_keys: &[String]) {
    if blob_keys.is_empty() {
        return;
    }
    let disk = match disk() {
        Ok(disk) => disk,
        Err(error) => {
            tracing::warn!(
                count = blob_keys.len(),
                %error,
                "failed to resolve storage disk while deleting attachment objects"
            );
            return;
        }
    };
    // Bounded concurrency on the current task: an S3 delete is a network round trip, and the lazy
    // purge runs inside login (BR-06), so deleting one key at a time would add latency per receipt.
    stream::iter(blob_keys)
        .for_each_concurrent(DELETE_CONCURRENCY, |blob_key| {
            let disk = &disk;
            async move {
                if let Err(error) = disk.delete(blob_key).await {
                    tracing::warn!(blob_key = %blob_key, %error, "failed to delete attachment object");
                }
            }
        })
        .await;
}

pub async fn delete_user_directory_best_effort(user_id: Uuid) {
    let prefix = user_id.to_string();
    let result = match disk() {
        Ok(disk) => disk.delete_directory(&prefix).await,
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        tracing::warn!(user_id = %user_id, %error, "failed to delete user attachment directory");
    }
}

#[cfg(test)]
mod tests {
    use laravel::config::filesystems::{LaravelCloudDisk, LocalDisk, ReadThroughDisk, S3Disk};

    use super::*;

    #[test]
    fn blob_key_follows_shared_prefix_and_random_jpg_format() {
        let user_id = laravel::str::uuid7();
        let first = new_blob_key(user_id);
        let second = new_blob_key(user_id);

        assert_ne!(first, second);
        let expected_prefix = format!("{user_id}/");
        assert!(first.starts_with(&expected_prefix));
        assert!(first.ends_with(".jpg"));
        let random_part = first
            .strip_prefix(&expected_prefix)
            .and_then(|s| s.strip_suffix(".jpg"))
            .expect("key should have expected prefix and .jpg suffix");
        let parsed = Uuid::parse_str(random_part).expect("random part should be a valid UUID");
        assert_eq!(parsed.get_version_num(), 4);
    }

    #[test]
    fn private_local_disk_is_allowed_outside_production_and_rejected_in_production() {
        let filesystems = Filesystems::default();
        assert!(validate_disk_config(&filesystems, false).is_ok());
        assert!(validate_disk_config(&filesystems, true).is_err());
    }

    #[test]
    fn public_disks_and_public_urls_are_rejected_per_nfr_07() {
        let public_local = Filesystems {
            default: "public".to_owned(),
            ..Filesystems::default()
        };
        assert!(validate_disk_config(&public_local, false).is_err());

        let mut custom_public = Filesystems::default();
        custom_public.add_disk("custom", LocalDisk::new("storage/app/custom").public());
        custom_public.default = "custom".to_owned();
        assert!(validate_disk_config(&custom_public, false).is_err());

        let mut public_s3 = Filesystems::default();
        public_s3.add_disk(
            "s3",
            S3Disk::new("opendx", "us-east-1").public_url("https://cdn.example.com"),
        );
        public_s3.default = "s3".to_owned();
        assert!(validate_disk_config(&public_s3, false).is_err());
        assert!(validate_disk_config(&public_s3, true).is_err());

        let mut public_cloud = Filesystems::default();
        public_cloud.add_disk(
            "cloud",
            LaravelCloudDisk::new("opendx", "https://r2.example.com", "k", "s")
                .public_url("https://public.example.com"),
        );
        public_cloud.default = "cloud".to_owned();
        assert!(validate_disk_config(&public_cloud, false).is_err());

        let mut read_through_public = Filesystems::default();
        read_through_public.add_disk("s3", S3Disk::new("opendx", "us-east-1"));
        read_through_public.add_disk("rt", ReadThroughDisk::new("s3", "public"));
        read_through_public.default = "rt".to_owned();
        assert!(validate_disk_config(&read_through_public, false).is_err());
    }

    #[test]
    fn private_s3_disk_is_allowed_in_development_and_production() {
        let mut filesystems = Filesystems::default();
        filesystems.add_disk("s3", S3Disk::new("opendx", "us-east-1"));
        filesystems.default = "s3".to_owned();

        assert!(validate_disk_config(&filesystems, false).is_ok());
        assert!(validate_disk_config(&filesystems, true).is_ok());
    }
}
