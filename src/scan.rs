use anyhow::{bail, Context, Result};
use image::DynamicImage;
use image_hasher::Hasher;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

use crate::db::NewImage;

/// All image extensions we can decode. Most go through the pure-Rust `image`
/// crate; HEIC/HEIF are decoded via the macOS built-in `sips` tool.
pub const SUPPORTED_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tiff", "tif", "heic", "heif",
];

/// Extensions that require decoding through `sips` rather than the `image` crate.
const HEIC_EXTS: &[&str] = &["heic", "heif"];

fn ext_lower(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
}

fn is_heic(path: &Path) -> bool {
    ext_lower(path)
        .map(|e| HEIC_EXTS.contains(&e.as_str()))
        .unwrap_or(false)
}

/// Recursively find decodable image files under `input`, excluding anything
/// inside `exclude` (typically the output dir, so moved files aren't re-scanned).
pub fn discover(input: &Path, exclude: &Path) -> Vec<PathBuf> {
    let exclude = exclude.canonicalize().unwrap_or_else(|_| exclude.to_path_buf());
    let mut files = Vec::new();

    for entry in WalkDir::new(input).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if let Ok(canon) = path.canonicalize() {
            if canon.starts_with(&exclude) {
                continue;
            }
        }
        if let Some(e) = ext_lower(path) {
            if SUPPORTED_EXTS.contains(&e.as_str()) {
                files.push(path.to_path_buf());
            }
        }
    }

    files
}

/// Seconds since the Unix epoch for a file's modification time (0 on failure).
pub fn mtime_secs(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Decode any supported image into memory.
pub fn load_image(path: &Path) -> Result<DynamicImage> {
    if is_heic(path) {
        decode_heic(path)
    } else {
        image::open(path).with_context(|| format!("decoding image {}", path.display()))
    }
}

/// Decode a HEIC/HEIF file by converting it to a temporary PNG with the macOS
/// `sips` tool, then loading that. No external libraries required.
fn decode_heic(path: &Path) -> Result<DynamicImage> {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!("imgimg-{}-{}.png", std::process::id(), n));

    let output = Command::new("sips")
        .args(["-s", "format", "png"])
        .arg(path)
        .arg("--out")
        .arg(&tmp)
        .output()
        .context("running `sips` to decode HEIC (requires macOS)")?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&tmp);
        bail!(
            "sips could not decode {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }

    let img = image::open(&tmp)
        .with_context(|| format!("reading converted HEIC for {}", path.display()));
    let _ = std::fs::remove_file(&tmp);
    img
}

/// Decode an image and compute its perceptual hash plus basic metadata.
pub fn hash_file(path: &Path, hasher: &Hasher) -> Result<NewImage> {
    let meta = std::fs::metadata(path)
        .with_context(|| format!("reading metadata for {}", path.display()))?;
    let img = load_image(path)?;
    let width = img.width();
    let height = img.height();
    let hash = hasher.hash_image(&img);

    Ok(NewImage {
        path: path.to_string_lossy().into_owned(),
        file_size: meta.len(),
        width,
        height,
        mtime: mtime_secs(&meta),
        hash: hash.to_base64(),
    })
}
