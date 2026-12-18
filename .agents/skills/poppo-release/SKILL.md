---
name: poppo-release
description: Prepare, verify or publish Poppo macOS releases, including the universal ZIP, Developer ID signing, Apple notarization, Sparkle updates and the Homebrew cask. Use for release readiness, packaging and rollback.
---

# Release Poppo

Work from the repository root. Read [the release procedure](../../../macos/UPDATES.md)
for commands, including which ones use credentials or contact Apple.

## Choose the scope

- For a status check, inspect the source, available identities, current assets
  and published versions. Report what is missing without mutating them.
- For preparation, build a local candidate, inspect it and rehearse an upgrade
  on disposable data. Stop at the first missing signing prerequisite and
  continue independent checks. Keep local builds separate from final assets.
- For an authorized distribution, confirm the exact revision, remote, tag,
  marketing version and increasing build number. Confirm the requested
  distribution method. A missing certificate alone never selects ad hoc distribution.

## Check the handoffs

1. Run the [project checks](../../../README.md#build-from-source). Inspect the
   ZIP extracted from the build output. Verify the bundled CLI, both architectures,
   licenses and user skill. Check a paused timer and at least one finished
   session across the upgrade. Keep personal data out of release notes.
2. For a notarized release, require Developer ID, accepted notarization,
   a stapled ticket and successful preflight. Check any timed-out submission
   by ID before retrying. For an explicitly authorized ad hoc release, use
   `preflight --ad-hoc` and `feed --ad-hoc`. Explain first-launch restrictions
   in both READMEs, the release notes and the cask. Keep Sparkle verification
   enabled for both methods.
3. Pin the final ZIP by digest. Verify the feed signature, version, build,
   URL and archive length against that ZIP. Recreate the checksum, feed and
   cask digest if the ZIP changes. Never substitute a new Sparkle key to
   resolve an unexpected mismatch.
4. Check for existing drafts, tags and published assets before writing.
   Publish the verified ZIP, checksum and feed together. Download them from
   the public release, compare all three and verify the latest feed URL
   before updating the tap. Verify the installed app and CLI.
5. Report the tested build, artifact digest, migration result, publication
   status and remaining blockers separately. For an authorized announcement,
   confirm public availability and check for queued or existing posts first.

If an external action has an uncertain result, inspect its destination before
retrying. Follow the recovery section of the procedure if a published build fails.
