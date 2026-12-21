//! Check a concrete premise or trace against a Lean model during tests.
use std::{fs, process::Command};

// Callers render typed values and fixed constructors, never raw user data.
pub fn check_lean(case: &str, model: &str, equation: String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Replay.lean");
    fs::write(
        &file,
        format!("{model}\nexample : {equation} := by decide\n"),
    )
    .unwrap();
    let result = Command::new("lean")
        .args(["-E", "hasSorry"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{case}: {}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
