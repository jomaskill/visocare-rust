use laravel::config::filesystems::{DiskConfig, Filesystems, LocalDisk, S3Disk};
use laravel::config::{self, Env};

use crate::support::storage::{DOCUMENTS, PHOTOS};

/// The two Cloudflare R2 buckets the PHP app writes to: `r2` for photos and
/// `r2-docs` for signed documents, which carry CPF and health data and are
/// never given a public URL. Without R2 credentials, as in local work, both
/// fall back to directories under `storage/app`.
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    filesystems.add_disk(PHOTOS, photos(env));
    filesystems.add_disk(DOCUMENTS, documents(env));

    filesystems
}

fn photos(env: &Env) -> DiskConfig {
    match r2(env, "R2_BUCKET") {
        Some(disk) => match env.get::<String>("R2_URL") {
            Some(url) => disk.public_url(url).into(),
            None => disk.into(),
        },
        None => LocalDisk::new("storage/app/r2").mount("/r2").public().into(),
    }
}

fn documents(env: &Env) -> DiskConfig {
    match r2(env, "R2_DOCS_BUCKET") {
        Some(disk) => disk.into(),
        None => LocalDisk::new("storage/app/r2-docs").into(),
    }
}

fn r2(env: &Env, bucket: &str) -> Option<S3Disk> {
    let bucket = env.get::<String>(bucket).filter(|name| !name.is_empty())?;

    let mut disk = S3Disk::new(bucket, "auto").path_style();

    if let Some(endpoint) = env.get::<String>("R2_ENDPOINT") {
        disk = disk.endpoint(endpoint);
    }

    if let (Some(key), Some(secret)) = (
        env.get::<String>("R2_ACCESS_KEY_ID"),
        env.get::<String>("R2_SECRET_ACCESS_KEY"),
    ) {
        disk = disk.credentials(key, secret);
    }

    Some(disk)
}
