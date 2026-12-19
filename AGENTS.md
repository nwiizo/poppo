# Poppo

Poppo ships one macOS executable for the menu bar and the CLI. Keep the two
entry points compatible with existing timers and saved sessions.

- Run the checks in [Build from source](README.md#build-from-source) for code
  changes. Use a temporary `POPPO_HOME` and `REX_BIN=/usr/bin/false` for
  offline timer tests. Login items and app preferences live outside that directory.
- Use synthetic data in screenshots and fixtures. Keep credentials, signing
  material, personal reports and logs outside Git.
- For release preparation, verification or publication, follow
  [poppo-release](.agents/skills/poppo-release/SKILL.md) and the
  [macOS release procedure](macos/UPDATES.md). Keep the maintainer skill in
  the repository. Only [the user skill](skills/poppo/SKILL.md) ships in Poppo.app.
- Preserve existing changes. Commit, push, submit to Apple, publish a release,
  update a tap or announce a release only within the user's authorized scope.
- For changes to Rex auto-start or automatic restart, run the specification
  checks in the README. Maintainers with a Lean-enabled rust-harness can run
  `rust-harness check . --verify scripts/verify-specs` on macOS. Keep the
  [models and proofs](README.md#check-the-timer-specifications) aligned with
  the observable behavior and preserve existing [required cases](quint/required.txt).
