#!/bin/sh
# Run from the crate root with `sh macos/bundle.sh`.
# For a local ZIP use --universal. See UPDATES.md for Developer ID signing.
set -eu
cd "$(dirname "$0")/.."
target=${CARGO_TARGET_DIR:-target}
# Embed the running build, even if a newer app is staged on disk.
POPPO_BUILD_NUMBER=$(plutil -extract CFBundleVersion raw macos/Info.plist)
export POPPO_BUILD_NUMBER
identity=
if [ "$#" = 3 ] && [ "$1" = --universal ] && [ "$2" = --sign ]; then
    identity=$3
    # Select one identity by its full fingerprint. Never fall back to ad hoc.
    case "$identity" in
        *[!0-9A-Fa-f]*|'') echo 'Expected a Developer ID Application SHA-1 fingerprint.' >&2; exit 2 ;;
    esac
    if [ "${#identity}" != 40 ] || ! security find-identity -v -p codesigning |
        grep -iFq "$identity \"Developer ID Application:"; then
        echo 'No matching Developer ID Application signing identity.' >&2
        exit 1
    fi
    set -- --universal
fi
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
    echo 'Usage: sh macos/bundle.sh [--universal [--sign SHA1]]' >&2
    exit 2
fi
app="$dist/Poppo.app"
sh macos/sparkle.sh embed "$app"
icons="$dist/Poppo.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons"
install -m 755 "$binary" "$app/Contents/MacOS/poppo"
install -m 644 macos/Info.plist "$app/Contents/Info.plist"
mkdir -p "$app/Contents/Resources/ja.lproj"
plutil -lint macos/ja.lproj/InfoPlist.strings
install -m 644 macos/ja.lproj/InfoPlist.strings "$app/Contents/Resources/ja.lproj/"
install -m 644 LICENSE "$app/Contents/Resources/LICENSE"
mkdir -p "$app/Contents/Resources/skills/poppo"
install -m 644 skills/poppo/SKILL.md "$app/Contents/Resources/skills/poppo/SKILL.md"
magick -background none macos/Poppo.svg "$dist/Poppo.png"
# Two 40×40 template frames per MenuIcon, in discriminant order.
magick -background none macos/Status.svg macos/menu/flight.svg \
    macos/menu/clock.svg macos/menu/clock-tick.svg \
    macos/menu/tomato.svg macos/menu/tomato-tilt.svg \
    -append -depth 8 "rgba:$app/Contents/Resources/Status.rgba"
for size in 16 32 128 256 512; do
    magick "$dist/Poppo.png" -resize "$size" "$icons/icon_${size}x${size}.png"
    magick "$dist/Poppo.png" -resize "$((size * 2))" "$icons/icon_${size}x${size}@2x.png"
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Poppo.icns"
plutil -lint "$app/Contents/Info.plist"
if [ -n "$identity" ]; then
    framework="$app/Contents/Frameworks/Sparkle.framework"
    version_dir="$framework/Versions/Current"
    for component in "$version_dir/XPCServices/Downloader.xpc" \
                     "$version_dir/XPCServices/Installer.xpc" \
                     "$version_dir/Autoupdate" "$version_dir/Updater.app" "$framework"; do
        codesign --force --options runtime --timestamp --sign "$identity" \
            --preserve-metadata=identifier,entitlements "$component"
    done
    codesign --force --options runtime --timestamp --sign "$identity" "$app"
else
    codesign --force --sign - "$app"
fi
codesign --verify --deep --strict "$app"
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
