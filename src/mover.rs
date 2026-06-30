use anyhow::{Context, Result};
use chrono::{Local, TimeZone};
use std::path::{Path, PathBuf};

use crate::dedup::DupGroup;

/// Result of relocating a single duplicate.
pub struct Moved {
    pub id: i64,
    pub to: PathBuf,
}

/// ISO-ish timestamp reduced to digits only: YYYYMMDDHHMMSS in local time.
fn timestamp_digits(mtime: i64) -> String {
    match Local.timestamp_opt(mtime, 0).single() {
        Some(dt) => dt.format("%Y%m%d%H%M%S").to_string(),
        None => "00000000000000".to_string(),
    }
}

/// Build a unique destination path: <ts>_<counter><.ext>, bumping the counter
/// until the name is free.
fn unique_dest(output: &Path, mtime: i64, ext: Option<&str>, counter: &mut u64) -> PathBuf {
    let ts = timestamp_digits(mtime);
    loop {
        let name = match ext {
            Some(e) => format!("{ts}_{c}.{e}", c = *counter, e = e),
            None => format!("{ts}_{c}", c = *counter),
        };
        let candidate = output.join(name);
        *counter += 1;
        if !candidate.exists() {
            return candidate;
        }
    }
}

/// Rename, falling back to copy + delete across filesystem boundaries.
fn relocate(src: &Path, dest: &Path) -> Result<()> {
    match std::fs::rename(src, dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(src, dest)
                .with_context(|| format!("copying {} -> {}", src.display(), dest.display()))?;
            std::fs::remove_file(src)
                .with_context(|| format!("removing original {}", src.display()))?;
            Ok(())
        }
    }
}

/// Move every duplicate (non-keeper) into `output`, renamed with a digits-only
/// timestamp and an incrementing counter. Returns the relocations performed.
pub fn move_duplicates(groups: &[DupGroup], output: &Path) -> Result<Vec<Moved>> {
    std::fs::create_dir_all(output)
        .with_context(|| format!("creating output dir {}", output.display()))?;

    let mut counter: u64 = 1;
    let mut moved = Vec::new();

    for group in groups {
        for dup in &group.duplicates {
            let src = PathBuf::from(&dup.path);
            if !src.exists() {
                eprintln!("  skipping (missing on disk): {}", dup.path);
                continue;
            }
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_string());
            let dest = unique_dest(output, dup.mtime, ext.as_deref(), &mut counter);
            relocate(&src, &dest)?;
            moved.push(Moved { id: dup.id, to: dest });
        }
    }

    Ok(moved)
}
