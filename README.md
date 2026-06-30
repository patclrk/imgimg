# imgimg

A command-line utility that finds **perceptual duplicates** among images in a
directory and relocates the redundant copies. Near-duplicates (re-encodes,
resizes, format changes, light edits) are detected via perceptual hashing, not
byte-for-byte comparison.

## How it works

1. Recursively scans the **input** directory for images.
2. Computes a perceptual hash (dHash / gradient, 64-bit) for each image,
   caching results in a SQLite database so re-runs only hash new or changed files.
3. Groups images whose hashes are within a Hamming-distance **threshold** and
   records the groups in the database.
4. Prints a duplicate report (groups, files to move, space reclaimable).
5. Prompts before moving anything.
6. Moves every duplicate except the **keeper** into the **output** directory,
   renaming each to a digits-only timestamp plus an incrementing counter, e.g.
   `20260627164003_1.png`. The keeper is the highest-resolution image in the
   group (tie-break: largest file size).

## Supported formats

PNG, JPEG, GIF, WebP, BMP, TIFF (via the pure-Rust `image` crate), plus
**HEIC/HEIF**.

HEIC/HEIF files are decoded with the macOS built-in `sips` tool, so no external
libraries (e.g. `libheif`) are required and the binary stays self-contained.
This means HEIC support is macOS-only; on other platforms HEIC files will fail
to decode and be reported as undecodable.

## Build

```sh
cargo build --release
```

## Usage

```sh
imgimg --input ./photos --output ./duplicates
```

| Flag | Description | Default |
| --- | --- | --- |
| `-i, --input <DIR>` | Directory to scan (recursive). | required |
| `-o, --output <DIR>` | Where duplicates are moved. | required |
| `-t, --threshold <N>` | Max Hamming distance to call images duplicates. Lower = stricter; `0` = exact hash match. | `10` |
| `--db <PATH>` | SQLite database location. | `<output>/imgimg.db` |
| `-y, --yes` | Move without the confirmation prompt. | off |
| `--dry-run` | Report only; never move files. | off |

Files already inside the output directory are excluded from scanning, so it is
safe to point output anywhere — including inside the input tree.

### Tuning the threshold

- `0–4`: only very close matches (re-saves, minor recompression).
- `5–12`: resizes and moderate edits (default range).
- `13+`: looser; may group visually similar but distinct images.

## Database

Two tables in SQLite:

- `images` — path, size, dimensions, mtime, and base64 perceptual hash.
- `duplicate_groups` — which images belong to which group and the keeper flag.

## Smoke test

`examples/gen.rs` writes a small set of test images (a duplicate trio plus two
distinct images):

```sh
cargo run --example gen -- /tmp/imgtest/in
cargo run -- --input /tmp/imgtest/in --output /tmp/imgtest/out --dry-run
```
