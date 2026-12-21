#!/bin/sh
# Run from the crate root. Use inspect for local builds, preflight for distribution.
# Ad hoc releases require an explicit --ad-hoc on both preflight and feed.
set -eu
usage() {
    echo 'Usage: sh macos/sparkle.sh embed APP_PATH | inspect | staple | preflight [--ad-hoc] | feed [--ad-hoc]' >&2
    exit 2
}
adhoc=false
case "${1:-}" in
    embed) [ "$#" = 2 ] && [ -n "$2" ] || usage ;;
    inspect|staple) [ "$#" = 1 ] || usage ;;
    preflight|feed)
        if [ "$#" = 2 ] && [ "$2" = --ad-hoc ]; then
            adhoc=true
        elif [ "$#" != 1 ]; then
            usage
        fi
        ;;
    *) usage ;;
esac
target=${CARGO_TARGET_DIR:-target}
version=2.11.0
sha=34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e
archive="Sparkle-$version.tar.xz"
mkdir -p "$target"
temp=$(mktemp -d "$target/sparkle.XXXXXXXX")
trap 'rm -rf "$temp"' EXIT
case "${1:-}" in
    embed) ;;
    inspect|staple|preflight|feed)
        account=com.nwiizo.poppo
        zip=Poppo-macOS-universal.zip
        mkdir "$temp/release"
        cp "$target/$zip" "$temp/release/"
        # Check the exact copy to be signed. A checksum for a different
        # filename must never authorize signing this archive.
        (cd "$temp/release" && shasum -a 256 "$zip") > "$temp/checksum"
        cmp "$target/$zip.sha256" "$temp/checksum"
        ditto -x -k "$temp/release/$zip" "$temp/inspection"
        app="$temp/inspection/Poppo.app"
        codesign --verify --deep --strict "$app"
        resources="$app/Contents/Resources"
        cmp LICENSE "$resources/LICENSE"
        cmp skills/poppo/SKILL.md "$resources/skills/poppo/SKILL.md"
        cmp macos/ja.lproj/InfoPlist.strings "$resources/ja.lproj/InfoPlist.strings"
        for file in Poppo.icns Status.rgba Sparkle-LICENSE; do
            test -s "$resources/$file" || { echo "Missing $file" >&2; exit 1; }
        done
        sparkle="$app/Contents/Frameworks/Sparkle.framework/Versions/Current"
        for binary in "$app/Contents/MacOS/poppo" "$sparkle/Sparkle" "$sparkle/Autoupdate" \
                      "$sparkle/Updater.app/Contents/MacOS/Updater" \
                      "$sparkle/XPCServices/Installer.xpc/Contents/MacOS/Installer" \
                      "$sparkle/XPCServices/Downloader.xpc/Contents/MacOS/Downloader"; do
            lipo "$binary" -verify_arch arm64 x86_64
        done
        info="$app/Contents/Info.plist"
        for field in CFBundleIdentifier CFBundleShortVersionString CFBundleVersion NSLocalNetworkUsageDescription SUFeedURL SUPublicEDKey; do
            if [ "$(plutil -extract "$field" raw "$info")" != "$(plutil -extract "$field" raw macos/Info.plist)" ]; then
                echo "Archive differs from macos/Info.plist at $field" >&2
                exit 1
            fi
        done
        test "$(plutil -extract CFBundleIdentifier raw "$info")" = "$account"
        test "$(plutil -extract SURequireSignedFeed raw "$info")" = true
        test "$(plutil -extract SURequireFeedBundleIdentifier raw "$info")" = true
        test "$(plutil -extract SUVerifyUpdateBeforeExtraction raw "$info")" = true
        release=$(plutil -extract CFBundleShortVersionString raw "$info")
        key=$(plutil -extract SUPublicEDKey raw "$info")
        echo "Verified Poppo $release archive, resources, architectures and update settings."
        if [ "$1" = inspect ]; then exit 0; fi

        if [ "$adhoc" = true ]; then
            for arch in arm64 x86_64; do
                if ! codesign -dv --arch "$arch" --verbose=4 "$app" 2>&1 | grep -qx 'Signature=adhoc'; then
                    echo "Expected an ad hoc signature for $arch." >&2
                    exit 1
                fi
            done
            echo 'Ad hoc distribution: no Developer ID or Apple notarization. Include the first-launch warning.' >&2
        elif ! codesign -dv --verbose=4 "$app" 2>&1 | grep -q '^Authority=Developer ID Application:'; then
            echo 'Distribution requires a Developer ID Application signature.' >&2
            exit 1
        elif [ "$1" = staple ]; then
            xcrun stapler staple "$app"
            xcrun stapler validate "$app"
            # Preserve the exact ZIP submitted to Apple for the notarization log.
            output="$target/notarized"
            mkdir "$output"
            ditto -c -k --keepParent "$app" "$output/$zip"
            (cd "$output" && shasum -a 256 "$zip" > "$zip.sha256")
            CARGO_TARGET_DIR="$output" sh macos/sparkle.sh preflight
            exit 0
        else
            xcrun stapler validate "$app"
            if command -v syspolicy_check >/dev/null; then
                syspolicy_check distribution "$app"
            fi
            spctl --assess --type execute --verbose=2 "$app"
        fi
        if [ "$1" = preflight ]; then exit 0; fi
        ;;
esac
if [ ! -f "$target/$archive" ]; then
    curl -q --proto '=https' -fsSL --retry 2 --max-time 120 \
        "https://github.com/sparkle-project/Sparkle/releases/download/$version/$archive" \
        -o "$temp/download"
    mv "$temp/download" "$target/$archive"
fi
cp "$target/$archive" "$temp/$archive"
(cd "$temp" && printf '%s  %s\n' "$sha" "$archive" | shasum -a 256 -c - && tar -xf "$archive")
case "${1:-}" in
    embed)
        mkdir -p "$2/Contents/Frameworks" "$2/Contents/Resources"
        ditto "$temp/Sparkle.framework" "$2/Contents/Frameworks/Sparkle.framework"
        install -m 644 "$temp/LICENSE" "$2/Contents/Resources/Sparkle-LICENSE"
        ;;
    feed)
        if [ "$key" != "$("$temp/bin/generate_keys" --account "$account" -p)" ]; then
            echo 'The Poppo signing key does not match this app.' >&2
            exit 1
        fi
        prefix="https://github.com/nwiizo/poppo/releases/download/v$release/"
        "$temp/bin/generate_appcast" --account "$account" --download-url-prefix "$prefix" "$temp/release"
        feed="$temp/release/appcast.xml"
        "$temp/bin/sign_update" --account "$account" --verify "$feed"
        # A signed feed can still point to the wrong asset or version.
        enclosure=/rss/channel/item/enclosure
        test "$(xmllint --nonet --xpath "count($enclosure)" "$feed")" = 1
        test "$(xmllint --nonet --xpath "string($enclosure/@url)" "$feed")" = "$prefix$zip"
        test "$(xmllint --nonet --xpath "string($enclosure/@length)" "$feed")" = "$(stat -f %z "$target/$zip")"
        build=$(plutil -extract CFBundleVersion raw "$info")
        test "$(xmllint --nonet --xpath "string(/rss/channel/item/*[local-name()='version'])" "$feed")" = "$build"
        test "$(xmllint --nonet --xpath "string(/rss/channel/item/*[local-name()='shortVersionString'])" "$feed")" = "$release"
        signature=$(xmllint --nonet --xpath "string($enclosure/@*[local-name()='edSignature'])" "$feed")
        test -n "$signature"
        "$temp/bin/sign_update" --account "$account" --verify "$temp/release/$zip" "$signature"
        cmp "$target/$zip" "$temp/release/$zip"
        mv "$feed" "$target/appcast.xml"
        ;;
esac
