#!/usr/bin/env bash
# Build Corruption and assemble the VST3 bundle. Usage: ./bundle.sh [--install]
set -euo pipefail
cd "$(dirname "$0")"
ROOT="$(pwd)"

APP="Corruption"
VERSION="$(awk '
  /^[[:space:]]*\[/ { in_pkg = ($0 ~ /^[[:space:]]*\[package\][[:space:]]*$/) }
  in_pkg && /^[[:space:]]*version[[:space:]]*=/ {
    line = $0
    sub(/^[^"]*"/, "", line)
    sub(/".*$/, "", line)
    print line
    exit
  }
' Cargo.toml)"

if [[ -z "$VERSION" ]]; then
    echo "Could not read the package version from Cargo.toml." >&2
    exit 1
fi

NOTICES="THIRD-PARTY-NOTICES.txt"
if [[ ! -f "$NOTICES" ]]; then
    echo "Missing $NOTICES. Run: python3 scripts/notices.py" >&2
    exit 1
fi

OUT_DIR="target/bundled"
BUNDLE="$OUT_DIR/$APP.vst3"

case "$(uname -s)" in
    MINGW*|MSYS*|CYGWIN*) PLATFORM="windows" ;;
    Darwin*) PLATFORM="macos" ;;
    Linux*) PLATFORM="linux" ;;
    *)
        echo "Unsupported platform: $(uname -s)" >&2
        exit 1
        ;;
esac

# Keep the builder's home and project folders out of the shipped binary. \x1f separates flags, so paths may hold spaces.
native() { if [[ "$PLATFORM" == "windows" ]]; then cygpath -w "$1"; else echo "$1"; fi; }
FLAGS="--remap-path-prefix=$(native "${CARGO_HOME:-$HOME/.cargo}")=cargo"
FLAGS+=$'\x1f'"--remap-path-prefix=$(native "${RUSTUP_HOME:-$HOME/.rustup}")=rustup"
FLAGS+=$'\x1f'"--remap-path-prefix=$(native "$ROOT")=corruption"
# Static C runtime: the plugin must load on PCs without the Visual C++ redistributable.
if [[ "$PLATFORM" == "windows" ]]; then FLAGS+=$'\x1f-C\x1ftarget-feature=+crt-static'; fi
export CARGO_ENCODED_RUSTFLAGS="$FLAGS"

rm -rf "$BUNDLE"
mkdir -p "$OUT_DIR"

if [[ "$PLATFORM" == "windows" ]]; then
    cargo build --release --target x86_64-pc-windows-msvc
    mkdir -p "$BUNDLE/Contents/x86_64-win"
    cp target/x86_64-pc-windows-msvc/release/corruption.dll "$BUNDLE/Contents/x86_64-win/$APP.vst3"

elif [[ "$PLATFORM" == "macos" ]]; then
    # Apple Silicon starts at macOS 11.0; Intel runs back to 10.13.
    MACOSX_DEPLOYMENT_TARGET=11.0 cargo build --release --target aarch64-apple-darwin
    MACOSX_DEPLOYMENT_TARGET=10.13 cargo build --release --target x86_64-apple-darwin
    mkdir -p "$BUNDLE/Contents/MacOS"
    lipo -create \
        target/aarch64-apple-darwin/release/libcorruption.dylib \
        target/x86_64-apple-darwin/release/libcorruption.dylib \
        -output "$BUNDLE/Contents/MacOS/$APP"
    chmod +x "$BUNDLE/Contents/MacOS/$APP"

    cat > "$BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>${APP}</string>
    <key>CFBundleIdentifier</key>
    <string>com.prathameshkulkarni.corruption</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP}</string>
    <key>CFBundlePackageType</key>
    <string>BNDL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
</dict>
</plist>
EOF
    printf 'BNDL????' > "$BUNDLE/Contents/PkgInfo"
    codesign --force -s - "$BUNDLE"
    lipo -info "$BUNDLE/Contents/MacOS/$APP"

elif [[ "$PLATFORM" == "linux" ]]; then
    cargo build --release
    mkdir -p "$BUNDLE/Contents/x86_64-linux"
    cp target/release/libcorruption.so "$BUNDLE/Contents/x86_64-linux/$APP.so"
fi

cp LICENSE.md "$OUT_DIR/LICENSE.md"
cp "$NOTICES" "$OUT_DIR/$NOTICES"
echo "Bundled: $BUNDLE"

if [[ "$PLATFORM" == "windows" ]]; then
    ZIP_SUFFIX="windows-x64"
elif [[ "$PLATFORM" == "macos" ]]; then
    ZIP_SUFFIX="macos-universal"
else
    ZIP_SUFFIX="linux-x64"
fi
ZIP="$OUT_DIR/$APP-$VERSION-$ZIP_SUFFIX.zip"
STAGE="$OUT_DIR/.stage-$ZIP_SUFFIX"
rm -rf "$STAGE" "$ZIP"
mkdir -p "$STAGE"
cp -R "$BUNDLE" "$STAGE/$APP.vst3"
cp LICENSE.md "$STAGE/LICENSE.md"
cp "$NOTICES" "$STAGE/$NOTICES"

if [[ "$PLATFORM" == "windows" ]]; then
    ZIP_WIN="$(cygpath -w "$ROOT/$ZIP")"
    (cd "$STAGE" && powershell.exe -NoProfile -NonInteractive -Command \
        "Compress-Archive -Path '$APP.vst3','LICENSE.md','$NOTICES' -DestinationPath '$ZIP_WIN' -Force")
elif [[ "$PLATFORM" == "macos" ]]; then
    ditto -c -k --sequesterRsrc "$STAGE" "$ZIP"
else
    (cd "$STAGE" && zip -r -q "$ROOT/$ZIP" "$APP.vst3" LICENSE.md "$NOTICES")
fi
rm -rf "$STAGE"
echo "Packaged: $ZIP"

if [[ "${1:-}" == "--install" ]]; then
    if [[ -n "${VST3_DIR:-}" ]]; then
        DEST="$VST3_DIR"
    elif [[ "$PLATFORM" == "windows" ]]; then
        LOCAL_DIR="${LOCALAPPDATA:-$HOME/AppData/Local}"
        if [[ -n "${LOCALAPPDATA:-}" ]] && command -v cygpath >/dev/null 2>&1; then
            LOCAL_DIR="$(cygpath -u "$LOCALAPPDATA")"
        fi
        DEST="$LOCAL_DIR/Programs/Common/VST3"
    elif [[ "$PLATFORM" == "macos" ]]; then
        DEST="$HOME/Library/Audio/Plug-Ins/VST3"
    else
        DEST="$HOME/.vst3"
    fi

    if mkdir -p "$DEST" && rm -rf "$DEST/$APP.vst3" && cp -R "$BUNDLE" "$DEST/$APP.vst3"; then
        echo "Installed: $DEST/$APP.vst3"
    else
        echo "Install failed. Check write permissions for $DEST or set VST3_DIR." >&2
        exit 1
    fi
fi
