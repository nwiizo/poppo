use serde_json::{Value, json};
use std::process::Command;
use tempfile::TempDir;

fn run(home: &TempDir, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_poppo"))
        .env_clear()
        .env("HOME", home.path())
        .env("POPPO_HOME", home.path())
        .env("REX_BIN", "/usr/bin/false")
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}
#[test]
fn settings_round_trip_without_extending_the_strict_v012_config() {
    let home = TempDir::new().unwrap();
    let path = home.path().join("state.json");
    let preview =
        json!({"history":[],"note":"","config":{"parallel_limit":3,"resume_on_work":true}});
    std::fs::write(&path, preview.to_string()).unwrap();
    run(&home, &["settings", "--long-run-minutes", "42"]);
    let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let current: Value = serde_json::from_str(&run(&home, &["settings"])).unwrap();
    for (key, value) in [
        ("parallel_limit", json!(3)),
        ("resume_on_work", json!(true)),
        ("long_run_minutes", json!(42)),
    ] {
        assert!(saved["config"].get(key).is_none(), "{key}");
        assert_eq!(current[key], value);
    }
    assert_eq!(saved["config"]["focus_minutes"], 25);
}

#[test]
fn quiet_is_scoped_to_one_round_and_limits_are_preferences() {
    let home = TempDir::new().unwrap();
    run(
        &home,
        &[
            "settings",
            "--parallel-limit",
            "3",
            "--long-run-minutes",
            "50",
            "--resume-on-work",
            "true",
        ],
    );
    run(&home, &["start", "--flow"]);
    run(&home, &["quiet", "on"]);
    let status = || serde_json::from_str::<Value>(&run(&home, &["status", "--json"])).unwrap();
    assert_eq!(status()["timer"]["quiet"], true);
    run(&home, &["stop"]);
    run(&home, &["start"]);
    assert_ne!(status()["timer"]["quiet"], true);
    assert!(run(&home, &["handoff", "--markdown"]).contains("レビュー待ち"));
}

#[test]
fn waiting_intervals_are_unioned_and_observation_gaps_excluded() {
    let home = TempDir::new().unwrap();
    let w = json!({"session_id":"session:a","block_id":"block:x","app":"Codex","record_id":"","at_ms":1000});
    let wait = json!({"work":w,"kind":"permission","ended_ms":6000,"resolved":true});
    let mut run_work = w.clone();
    run_work["block_id"] = json!("block:b");
    run_work["ended_ms"] = json!(4000);
    let entry = json!({"started_ms":1000,"ended_ms":6000,"mode":"Focus","task":"test","completed":false,"elapsed_ms":5000,
      "agents":{"observed":true,"parallel":{"runs":[run_work],"peak":1,"as_of_ms":6000,"overlap_ms":0,"incomplete":false}},
      "timeline":{"waits":[wait,wait],"gaps":[{"host":"lab","started_ms":2000,"ended_ms":3000}]}});
    std::fs::write(
        home.path().join("state.json"),
        json!({"timer":null,"note":"","history":[entry]}).to_string(),
    )
    .unwrap();
    let day: Value =
        serde_json::from_str(&run(&home, &["report", "--quarter", "1970-Q1", "--json"])).unwrap();
    assert_eq!(day["workload"]["unknown_ms"], 1000);
    assert_eq!(
        day["workload"]["partial_by_active"]["1"]["waiting_ms"],
        1000
    );
    assert_eq!(
        day["workload"]["partial_by_active"]["1"]["elapsed_ms"],
        1000
    );
    assert_eq!(day["workload"]["by_active"]["1"]["waiting_ms"], 2000);
    assert_eq!(day["workload"]["by_active"]["0"]["waiting_ms"], 2000);
    assert!(run(&home, &["report", "--quarter", "1970-Q1", "--markdown"]).contains("同時稼働"));
}

#[test]
fn carry_over_names_and_evidence_until_explicitly_reviewed() {
    let home = TempDir::new().unwrap();
    let row = json!({"session":"Project", "pane":"Build", "work":{"app":"Codex","title":"Check PR",
        "at_ms":1000,"session_id":"session:a@lab","block_id":"block:1","record_id":""},
        "at_break":true,"unknown":false,"completed_ms":2000,"during_break":true,"id":1});
    std::fs::write(
        home.path().join("state.json"),
        json!({"timer":null,"note":"","history":[],
        "attention":{"reviews":[row],"next_id":1}})
        .to_string(),
    )
    .unwrap();
    run(&home, &["language", "en"]);
    let link = "https://example.org/build/37";
    run(&home, &["evidence", "1", link]);
    let md = run(&home, &["handoff", "--markdown"]);
    assert!(
        md.contains("Project / Build") && md.contains(link) && md.contains("To review"),
        "{md}"
    );
    let q: Value = serde_json::from_str(&run(&home, &["handoff", "--json"])).unwrap();
    assert_eq!(q["reviews"][0]["evidence"], link);
    run(&home, &["reviewed", "1"]);
    assert!(!run(&home, &["handoff"]).contains("Project / Build"));
}
