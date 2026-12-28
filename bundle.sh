#!/usr/bin/env bash
# Build the plugin and assemble the VST3 bundle. Usage: ./bundle.sh [--install]
set -euo pipefail
cd "$(dirname "$0")"

NAME="CORRUPT 2" # not CORRUPT: Windows ignores case, so installing would delete the JUCE corrupt.vst3
BUNDLE="target/bundled/$NAME.vst3"
DEST="${VST3_DIR:-C:/Prathamesh/Ableton/plugins}"

cargo build --release

rm -rf "$BUNDLE"
mkdir -p "$BUNDLE/Contents/x86_64-win"
cp target/release/corrupt.dll "$BUNDLE/Contents/x86_64-win/$NAME.vst3"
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
