mod cli;
mod db;
mod dedup;
mod mover;
mod scan;

use anyhow::{Context, Result};
use clap::Parser;
use image_hasher::{HashAlg, HasherConfig};
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use std::collections::HashMap;
use std::io::{self, Write};

use crate::db::{Db, ImageRecord, NewImage};

fn main() {
    if let Err(err) = run(cli::Cli::parse()) {
        eprintln!("error: {err:#}");
        std::process::exit(1);
    }
}

fn run(args: cli::Cli) -> Result<()> {
    if !args.input.is_dir() {
        anyhow::bail!("input directory does not exist: {}", args.input.display());
    }
    std::fs::create_dir_all(&args.output)
        .with_context(|| format!("creating output dir {}", args.output.display()))?;

    let db_path = args
        .db
        .clone()
        .unwrap_or_else(|| args.output.join("imgimg.db"));
    let mut database = Db::open(&db_path)
        .with_context(|| format!("opening database {}", db_path.display()))?;

    // 1) Discover image files.
    println!("Scanning {} ...", args.input.display());
    let files = scan::discover(&args.input, &args.output);
    if files.is_empty() {
        println!("No decodable images found. Nothing to do.");
        return Ok(());
    }
    println!("Found {} image(s).", files.len());

    // 2) Hash every file (reusing cached hashes for unchanged files).
    hash_all(&files, &database)?;

    // Build the working set of records for exactly the discovered files.
    let by_path: HashMap<String, ImageRecord> = database
        .all()?
        .into_iter()
        .map(|r| (r.path.clone(), r))
        .collect();
    let records: Vec<ImageRecord> = files
        .iter()
        .filter_map(|p| by_path.get(&p.to_string_lossy().into_owned()).cloned())
        .collect();

    // 3) Group likely duplicates and record them.
    let groups = dedup::group(&records, args.threshold)?;
    let group_rows: Vec<Vec<(i64, bool)>> = groups
        .iter()
        .map(|g| {
            let mut v = vec![(g.keeper.id, true)];
            v.extend(g.duplicates.iter().map(|d| (d.id, false)));
            v
        })
        .collect();
    database.record_groups(&group_rows)?;

    // 4) Show statistics.
    print_stats(&records, &groups, args.threshold);
    if groups.is_empty() {
        return Ok(());
    }

    // 5) Confirm.
    if args.dry_run {
        println!("\nDry run: no files were moved.");
        return Ok(());
    }
    if !args.yes && !confirm(&args.output, total_duplicates(&groups))? {
        println!("Aborted. No files were moved.");
        return Ok(());
    }

    // 6) Move and rename.
    let moved = mover::move_duplicates(&groups, &args.output)?;
    for m in &moved {
        database.update_path(m.id, &m.to.to_string_lossy())?;
    }
    println!(
        "\nMoved {} duplicate(s) into {}.",
        moved.len(),
        args.output.display()
    );

    Ok(())
}

/// Hash all files in parallel, skipping any already stored with a matching
/// size + mtime, and persist the new/changed ones.
fn hash_all(files: &[std::path::PathBuf], database: &Db) -> Result<()> {
    // Cache of (size, mtime) for files already hashed.
    let cached: HashMap<String, (u64, i64)> = database
        .all()?
        .into_iter()
        .map(|r| (r.path, (r.file_size, r.mtime)))
        .collect();

    let hasher = HasherConfig::new()
        .hash_size(8, 8)
        .hash_alg(HashAlg::Gradient)
        .to_hasher();

    let pb = ProgressBar::new(files.len() as u64);
    pb.set_style(
        ProgressStyle::with_template("  hashing [{bar:40}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("=>-"),
    );

    let results: Vec<Result<Option<NewImage>>> = files
        .par_iter()
        .map(|path| {
            let key = path.to_string_lossy().into_owned();
            let unchanged = std::fs::metadata(path).ok().is_some_and(|meta| {
                cached
                    .get(&key)
                    .map(|&(size, mtime)| size == meta.len() && mtime == scan::mtime_secs(&meta))
                    .unwrap_or(false)
            });
            pb.inc(1);
            if unchanged {
                return Ok(None);
            }
            scan::hash_file(path, &hasher).map(Some)
        })
        .collect();
    pb.finish_and_clear();

    let mut errors = 0;
    let mut hashed = 0;
    for r in results {
        match r {
            Ok(Some(img)) => {
                database.upsert(&img)?;
                hashed += 1;
            }
            Ok(None) => {}
            Err(e) => {
                errors += 1;
                eprintln!("  skip: {e:#}");
            }
        }
    }
    println!(
        "Hashed {} new/changed image(s){}.",
        hashed,
        if errors > 0 {
            format!(", {errors} undecodable")
        } else {
            String::new()
        }
    );
    Ok(())
}

fn total_duplicates(groups: &[dedup::DupGroup]) -> usize {
    groups.iter().map(|g| g.duplicates.len()).sum()
}

fn print_stats(records: &[ImageRecord], groups: &[dedup::DupGroup], threshold: u32) {
    let dup_count = total_duplicates(groups);
    let reclaimable: u64 = groups.iter().map(|g| g.reclaimable_bytes()).sum();

    println!("\n──────── duplicate report (threshold {threshold}) ────────");
    println!("  images analyzed : {}", records.len());
    println!("  duplicate groups: {}", groups.len());
    println!("  files to move   : {dup_count}");
    println!("  space reclaimed : {}", human_bytes(reclaimable));

    let preview = groups.len().min(10);
    for (i, g) in groups.iter().take(preview).enumerate() {
        println!(
            "\n  [{}] keep {}x{} ({}) {}",
            i + 1,
            g.keeper.width,
            g.keeper.height,
            human_bytes(g.keeper.file_size),
            g.keeper.path
        );
        for d in &g.duplicates {
            println!(
                "      dup  {}x{} ({}) {}",
                d.width,
                d.height,
                human_bytes(d.file_size),
                d.path
            );
        }
    }
    if groups.len() > preview {
        println!("\n  ... and {} more group(s).", groups.len() - preview);
    }
}

fn confirm(output: &std::path::Path, count: usize) -> Result<bool> {
    print!(
        "\nMove {count} suspected duplicate(s) to {}? [y/N] ",
        output.display()
    );
    io::stdout().flush().ok();
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}
