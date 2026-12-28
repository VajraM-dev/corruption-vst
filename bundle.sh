#!/usr/bin/env bash
# Build the plugin and assemble the VST3 bundle. Usage: ./bundle.sh [--install]
set -euo pipefail
cd "$(dirname "$0")"

NAME="CORRUPT 2" # not CORRUPT: Windows ignores case, so installing would delete the JUCE corrupt.vst3
BUNDLE="target/bundled/$NAME.vst3"
DEST="${VST3_DIR:-C:/Prathamesh/Ableton/plugins}"

# Static C runtime: the plugin must load on PCs without the Visual C++ redistributable.
RUSTFLAGS="-C target-feature=+crt-static" cargo build --release --target x86_64-pc-windows-msvc

rm -rf "$BUNDLE"
mkdir -p "$BUNDLE/Contents/x86_64-win"
cp target/x86_64-pc-windows-msvc/release/corrupt.dll "$BUNDLE/Contents/x86_64-win/$NAME.vst3"
echo "Bundled: $BUNDLE"

if [[ "${1:-}" == "--install" ]]; then
    if rm -rf "$DEST/$NAME.vst3" && cp -r "$BUNDLE" "$DEST/"; then
        echo "Installed: $DEST/$NAME.vst3"
    else
        echo "Install failed (needs admin?). Run from an elevated shell:" >&2
        echo "  cp -r \"$PWD/$BUNDLE\" \"$DEST/\"" >&2
        exit 1
    fi
fi
