imgimg — perceptual image de-duplicator
=======================================

A self-contained macOS command-line tool. No Rust, no installation of any
libraries required. Runs on both Apple Silicon and Intel Macs.

-----------------------------------------------------------------------
QUICK START
-----------------------------------------------------------------------

1. Open Terminal and cd into this folder, e.g.:

      cd ~/Downloads/imgimg

2. macOS quarantines apps downloaded from the internet. Clear it once:

      xattr -d com.apple.quarantine ./imgimg

   (If you get "No such xattr", that's fine — there was nothing to clear.)

3. Run it:

      ./imgimg --input ~/Pictures/SomeFolder --output ~/Pictures/Duplicates

   Or do a no-changes preview first:

      ./imgimg --input ~/Pictures/SomeFolder --output ~/Pictures/Duplicates --dry-run

To run it from anywhere as just `imgimg`, run the included installer:

      ./install.sh


-----------------------------------------------------------------------
WHAT IT DOES
-----------------------------------------------------------------------

Scans the input folder for images (PNG, JPEG, GIF, WebP, BMP, TIFF, and
HEIC/HEIF iPhone photos), finds perceptual duplicates (re-encodes, resizes,
format changes, light edits — not just identical files), and moves the
redundant copies into the output folder. The highest-resolution copy in each
group is kept.

Moved files are renamed to a timestamp + counter, e.g. 20260627164003_1.png.

It asks for confirmation before moving anything (use -y to skip the prompt,
or --dry-run to only report).

HEIC/HEIF photos are decoded using macOS's built-in tools — nothing extra to
install.


-----------------------------------------------------------------------
OPTIONS
-----------------------------------------------------------------------

  -i, --input  <DIR>    Folder to scan (recursive)        [required]
  -o, --output <DIR>    Where duplicates are moved         [required]
  -t, --threshold <N>   Match strictness, 0 = exact        [default: 10]
      --db <PATH>       SQLite database location           [default: <output>/imgimg.db]
  -y, --yes             Move without the confirmation prompt
      --dry-run         Report only; never move files
  -h, --help            Full help
