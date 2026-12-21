//! Replay named Quint examples against the Rust implementations. Report a
//! case only after all assertions pass so rust-harness can detect omissions.
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[path = "lean.rs"]
mod lean;
pub use lean::check_lean;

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
