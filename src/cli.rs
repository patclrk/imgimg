use clap::Parser;
use std::path::PathBuf;

/// Find perceptual-duplicate images in a directory and relocate the extras.
#[derive(Parser, Debug)]
#[command(name = "imgimg", version, about)]
pub struct Cli {
    /// Directory to scan for images (recursively).
    #[arg(short, long)]
    pub input: PathBuf,

    /// Directory to move suspected duplicates into (created if missing).
    #[arg(short, long)]
    pub output: PathBuf,

    /// Maximum Hamming distance between two hashes for images to be treated
    /// as duplicates. Lower = stricter. 0 means an exact hash match.
    #[arg(short, long, default_value_t = 10)]
    pub threshold: u32,

    /// Path to the SQLite database. Defaults to <output>/imgimg.db.
    #[arg(long)]
    pub db: Option<PathBuf>,

    /// Move duplicates without asking for confirmation.
    #[arg(short = 'y', long)]
    pub yes: bool,

    /// Scan, hash, and report only. Never move any files.
    #[arg(long)]
    pub dry_run: bool,
}
