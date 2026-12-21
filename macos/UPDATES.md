# Distributing Poppo for macOS

Publish one universal ZIP to [GitHub Releases](https://github.com/nwiizo/poppo/releases).
The Homebrew cask installs that ZIP and links the CLI to the executable in Poppo.app.
Sparkle downloads the same file for users who enable automatic updates. Poppo
v0.1.4 uses an ad hoc app signature without Apple notarization. Both distribution
methods below require the original Sparkle key to sign the ZIP and feed.

The [release skill](../.agents/skills/poppo-release/SKILL.md) describes what to
verify at each handoff. Run these commands from the repository root on macOS.
All output goes under `CARGO_TARGET_DIR` (default `target`). Use a fresh output
directory for each distribution attempt. Keep private keys, certificate requests,
notary logs, credentials and user history outside the repository.

## Rehearse without credentials

1. Check the version in `Cargo.toml`, `Cargo.lock` and `CFBundleShortVersionString`
   in `macos/Info.plist`. Use the tag `v<version>`. Increase `CFBundleVersion` for
   each new build, including replacements. Sparkle uses this build number for ordering.
2. Run the [build and test checks](../README.md#build-from-source). Check the
   versioned [Sparkle release](https://github.com/sparkle-project/Sparkle/releases)
   and its SHA-256 against the pin in `macos/sparkle.sh` when upgrading Sparkle.
3. Build and inspect a local candidate. These steps require no distribution keys.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
sh macos/bundle.sh --universal
sh macos/sparkle.sh inspect
```

`inspect` checks the ZIP digest, code signatures, bundled resources, Apple silicon
and Intel slices, bundle version and update settings. It accepts ad hoc builds.
`preflight` defaults to the Developer ID and notarization checks. CI confirms
that local builds pass the ad hoc checks and fail the notarized release checks.

### Upgrade rehearsal

Extract each trusted build into a different temporary directory. Use a fresh
`POPPO_HOME` for both CLI versions and set `REX_BIN=/usr/bin/false` for offline
tests. Use the actual executable at `Poppo.app/Contents/MacOS/poppo`.

- Finish a session, start another and pause it on the older version. Compare
  `status --json` and `report --date YYYY-MM-DD --json` on both versions.
  Compare the timer, saved time and completed entries. Ignore the query time.
- Resume and stop on the new version. Check that the older version reads the
  resulting entry. Verify the CLI symlink, menu bar, History and Settings in a
  disposable macOS account. App preferences and login items outlive `POPPO_HOME`.
- Repeat against the final archive. Test first launch from a browser download
  with normal Gatekeeper checks. Retain the previous known-good app and a
  private copy of the state before upgrading.

### Check Settings across Spaces

1. Open Settings on desktop A, close it and dismiss the panel. Switch to
   desktop B and reopen Poppo from the menu bar without quitting the app.
2. From Timer, Rex and a scrolled History view, open Settings using the gear
   and Command-comma. Close it with Done, Escape, Command-W or the window
   close button. Both windows must stay on B. Check that the previous tab
   and scroll position are preserved and the timer keeps running.
3. Repeat with a full-screen app and, when available, a second display.
   Check that neither display changes desktop. If you deliberately switch
   desktops, the next opening must follow your new desktop.

## Choose the distribution method

Confirm the Git remote, exact commit, clean release checkout and intended tag.
Check for an existing release or draft before creating one. Keep the Sparkle
signing key in the signing Mac's Keychain under the app's bundle identifier.
Only its public key belongs in `macos/Info.plist`. If the key is missing or
mismatched, recover it before continuing.

### Ad hoc distribution

Use this path only when the maintainer has chosen to distribute without Apple
notarization. Explain in the release notes, both READMEs and Homebrew caveats
that macOS may block the first launch of both the app and CLI. Include
[Apple's guidance](https://support.apple.com/guide/mac-help/mh40616/mac).
Keep Gatekeeper and quarantine enabled during testing.

```sh
sh macos/bundle.sh --universal
sh macos/sparkle.sh preflight --ad-hoc
```

Repeat the upgrade rehearsal on this ZIP. Continue at [Sign the feed and
publish](#sign-the-feed-and-publish) using the same directory. A failed
notarization does not authorize switching to this path.

### Developer ID and notarization

Use an existing **Developer ID Application** identity if the team has one.
Run `security find-identity -v -p codesigning` locally. If a new identity is
needed, have the Account Holder follow Apple's [certificate request](https://developer.apple.com/help/account/certificates/create-a-certificate-signing-request/)
and [Developer ID](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/)
instructions. Import the issued certificate on the Mac that holds the private
key. Keep an encrypted backup under the team's control.

Store notarization credentials interactively with
`xcrun notarytool store-credentials "$NOTARY_PROFILE"` after choosing a local
profile name. Use the same team as the Developer ID certificate.
Set `SIGNING_IDENTITY`
to the full SHA-1 fingerprint of the selected identity and `NOTARY_PROFILE` to
the local Keychain profile name. The signing step contacts Apple's timestamp
service. The submit step uploads the signed ZIP to Apple.

```sh
export CARGO_TARGET_DIR="$(mktemp -d "${TMPDIR:-/tmp}/poppo-release.XXXXXXXX")"
sh macos/bundle.sh --universal --sign "${SIGNING_IDENTITY:?}"
sh macos/sparkle.sh inspect
xcrun notarytool submit "$CARGO_TARGET_DIR/Poppo-macOS-universal.zip" \
  --keychain-profile "${NOTARY_PROFILE:?}" --wait
```

The build signs the embedded Sparkle services and helpers, framework and
then Poppo with the hardened runtime and secure timestamps. Save the submission
ID privately. After an interruption, use `xcrun notarytool info "$SUBMISSION_ID"
--keychain-profile "$NOTARY_PROFILE"` or `notarytool history` before retrying.
Review the [notary log](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution).
Continue only for an **Accepted** submission of these exact bytes.

```sh
sh macos/sparkle.sh staple
export CARGO_TARGET_DIR="$CARGO_TARGET_DIR/notarized"
sh macos/sparkle.sh preflight
```

`staple` attaches and validates the ticket, repacks the app in a new
`notarized/` directory and checks the resulting ZIP. Keep the original
submission unchanged. If a check fails, investigate before using the output.

## Sign the feed and publish

After the final upgrade rehearsal, use the same shell and final output
directory. This step accesses the Sparkle signing key.

| Distribution | Command |
| --- | --- |
| Ad hoc | `sh macos/sparkle.sh feed --ad-hoc` |
| Developer ID with stapled ticket | `sh macos/sparkle.sh feed` |

The command repeats distribution checks, verifies the key, signs the archive
and feed, then checks both signatures and the enclosure metadata. Editing the
feed invalidates its signature. Changing the ZIP also requires a new checksum,
feed and cask digest.

1. Attach `Poppo-macOS-universal.zip`, `Poppo-macOS-universal.zip.sha256` and
   `appcast.xml` from the final directory to the same draft GitHub release.
   Check the tag points to the tested commit. Include upgrade instructions and
   the verified signing and notarization status in the release notes. For
   ad hoc releases state explicitly that Apple has not notarized the app.
2. When authorized, publish as the latest stable release. Download all three
   assets again. Compare with the verified originals, check the SHA-256 and
   confirm the [latest feed URL](https://github.com/nwiizo/poppo/releases/latest/download/appcast.xml)
   returns the same feed. Check the enclosure points to this release's ZIP.
3. Once the downloads match, update `Casks/poppo.rb` in
   [nwiizo/homebrew-tap](https://github.com/nwiizo/homebrew-tap) within the
   authorized scope. Set the version and final SHA-256, retain the CLI link
   and set `auto_updates true`. Keep the warning until the distributed app
   passes the notarized release checks. Test a clean cask install and
   an upgrade, then run `poppo --version` and check the installed app path.
4. Users of v0.1.1 and earlier need one manual upgrade. On a build with Sparkle,
   verify a paused timer prevents an automatic restart. After saving the session
   and closing both windows, verify the idle grace period and history after
   relaunch. Use a separate bundle ID, signing key, data directory and feed for
   rehearsals. Never distribute a test update through the production feed.

## Recovery

If a check fails, stop the rollout and record which assets or channels changed.
After a timeout, inspect the submission, release or tap before retrying. Keep
a known-good public feed available. Revert the tap if it points to a bad build.
For local recovery, quit Poppo, preserve current data, restore the compatible
app and compare the paused timer and reports. Restore a state backup only after
checking for newer work. Distribute fixes as a new release with a higher build
number.
