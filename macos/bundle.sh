#!/bin/sh
# Run from the crate root with `sh macos/bundle.sh`.
# To build the release ZIP, use `sh macos/bundle.sh --universal`.
set -eu
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
if [ "$#" = 0 ]; then
    cargo build --release --locked
    dist=$target
    binary="$target/release/poppo"
elif [ "$#" = 1 ] && [ "$1" = --universal ]; then
    export MACOSX_DEPLOYMENT_TARGET=12.0
    export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
    cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
    dist=$(mktemp -d "$target/poppo-universal.XXXXXXXX")
    trap 'rm -rf "$dist"' EXIT
    binary="$dist/poppo"
    lipo -create "$target/aarch64-apple-darwin/release/poppo" \
        "$target/x86_64-apple-darwin/release/poppo" -output "$binary"
    lipo "$binary" -verify_arch arm64 x86_64
else
    echo 'Usage: sh macos/bundle.sh [--universal]' >&2
    exit 2
fi
app="$dist/Poppo.app"
icons="$dist/Poppo.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
install -m 755 "$binary" "$app/Contents/MacOS/poppo"
install -m 644 macos/Info.plist "$app/Contents/Info.plist"
install -m 644 LICENSE "$app/Contents/Resources/LICENSE"
mkdir -p "$app/Contents/Resources/skills/poppo"
install -m 644 skills/poppo/SKILL.md "$app/Contents/Resources/skills/poppo/SKILL.md"
magick -background none macos/Poppo.svg "$dist/Poppo.png"
magick -background none macos/Status.svg -depth 8 "rgba:$app/Contents/Resources/Status.rgba"
for size in 16 32 128 256 512; do
    magick "$dist/Poppo.png" -resize "$size" "$icons/icon_${size}x${size}.png"
    magick "$dist/Poppo.png" -resize "$((size * 2))" "$icons/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Poppo.icns"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
if [ "${1:-}" = --universal ]; then
    version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
    test "$("$app/Contents/MacOS/poppo" --version)" = "poppo $version"
    archive=Poppo-macOS-universal.zip
    ditto -c -k --norsrc --noextattr --keepParent "$app" "$dist/$archive"
    mv "$dist/$archive" "$target/$archive"
    (cd "$target" && shasum -a 256 "$archive" > "$archive.sha256")
    printf '%s\n' "$target/$archive" "$target/$archive.sha256"
else
    printf '%s\n' "$app"
fi
