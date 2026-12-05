#!/usr/bin/env bash
set -euo pipefail

TARGET="${1:-$(rustc -vV | sed -n 's/^host: //p')}"
SUFFIX=""
case "$TARGET" in
  *windows*) SUFFIX=".exe" ;;
esac

cargo build --release --manifest-path helper/Cargo.toml --target "$TARGET"
DEST="src-tauri/binaries/f2gh-helper-${TARGET}${SUFFIX}"
mkdir -p "$(dirname "$DEST")"
cp "target/${TARGET}/release/f2gh-helper${SUFFIX}" "$DEST"
chmod +x "$DEST"
echo "helper ready: $DEST"
