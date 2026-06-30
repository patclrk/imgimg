#!/bin/bash
# Installs imgimg to /usr/local/bin so you can run `imgimg` from anywhere.
set -e

SRC="$(cd "$(dirname "$0")" && pwd)/imgimg"
DEST="/usr/local/bin/imgimg"

# Clear the download quarantine flag if present.
xattr -d com.apple.quarantine "$SRC" 2>/dev/null || true

echo "Installing imgimg to $DEST (may prompt for your password)..."
sudo mkdir -p /usr/local/bin
sudo cp "$SRC" "$DEST"
sudo chmod +x "$DEST"

echo "Done. Try:  imgimg --help"
