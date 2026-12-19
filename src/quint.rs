//! Replay named Quint examples against the Rust implementations. Report a
//! case only after all assertions pass so rust-harness can detect omissions.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

// Only the test's typed integer and boolean lists enter each concrete proof.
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

pub fn replay(model: &str, cases: &[&str], check: impl Fn(&str, &[Value])) {
    let temp = tempfile::tempdir().unwrap();
    let spec = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("quint")
        .join(format!("{model}.qnt"));
    let result = Command::new("quint")
        .args(["test", "--backend=rust", "--out-itf={test}.json"])
        .arg(spec)
        .current_dir(temp.path())
        .status()
        .unwrap();
    assert!(result.success(), "Quint failed for {model}");
    for case in cases {
        let data = fs::read(temp.path().join(format!("{case}.json"))).unwrap();
        let trace: Value = serde_json::from_slice(&data).unwrap();
        let steps = trace["states"].as_array().unwrap();
        assert!(steps.len() > 1, "empty trace for {case}");
        check(case, &steps[1..]);
        println!("PASS {model}/{case}");
    }
}
