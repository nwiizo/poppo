use serde_json::{Value, json};
use std::process::{Command, Output};
use tempfile::TempDir;

fn report(home: &TempDir, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_poppo"))
        .env_clear()
        .env("TZ", "Asia/Tokyo")
        .env("HOME", home.path())
        .env("POPPO_HOME", home.path())
        .env("REX_BIN", "/usr/bin/false")
        .arg("report")
        .args(args)
        .output()
        .unwrap()
}

fn text(home: &TempDir, args: &[&str]) -> String {
    let output = report(home, args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn history() -> TempDir {
    let home = TempDir::new().unwrap();
    let boundary = "2026-04-01T00:00:00+09:00"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_millisecond();
    let entry = |end: i64, mode: &str| {
        let run = |session: &str, block: &str, from: i64, to: i64| {
            json!({
                "session_id":session,"block_id":block,"app":"Codex","record_id":block,
                "at_ms":end-600000+from,"ended_ms":end-600000+to
            })
        };
        json!({"mode":mode,"task":"Task","elapsed_ms":600000,"ended_ms":end,"completed":true,
            "agents":{"sessions":{"session:a":"Poppo | UI","session:a@lab":"Remote"},
            "parallel":{"runs":[run("session:a","b",120000,360000),
                run("session:a","a",0,300000),run("session:a","c",540000,600000),
                run("session:a@lab","r",60000,300000)],
                "peak":3,"overlap_ms":240000,"as_of_ms":end,"incomplete":false}}})
    };
    let data = json!({"timer":null,"note":"","history":[
        entry(boundary-1,"Focus"),entry(boundary,"Flow"),
        entry(boundary+86400000,"Focus"),entry(boundary+90000000,"Break")
    ]});
    std::fs::write(home.path().join("state.json"), data.to_string()).unwrap();
    home
}

#[test]
fn date_unions_intervals_for_each_rex_session() {
    // Given overlapping, unordered runs, a gap and a remote session with the same local ID
    let home = history();
    // When the timer ends exactly at local midnight
    let day: Value =
        serde_json::from_str(&text(&home, &["--date", "2026-04-01", "--json"])).unwrap();
    // Then the first session worked 6 + 1 minutes, and the remote worked 4.
    assert_eq!(day["sessions"][0]["active_ms"], 420000);
    assert_eq!(day["sessions"][1]["active_ms"], 240000);
    assert_eq!(day["sessions"][1]["session_id"], "session:a@lab");
    assert_eq!(day["entries"].as_array().unwrap().len(), 1);
}

#[test]
fn quarter_reports_are_compact_and_match_daily_totals() {
    // Given a March record, two April work rounds and a break
    let home = history();
    // When selecting Q2, only the April rounds contribute to session time.
    let q: Value = serde_json::from_str(&text(&home, &["--quarter", "2026-Q2", "--json"])).unwrap();
    assert_eq!(q["focus_ms"], 1200000);
    assert_eq!(q["break_ms"], 600000);
    assert_eq!(q["days"]["2026-04-01"]["focus_ms"], 600000);
    assert_eq!(q["days"].as_object().unwrap().len(), 2);
    assert_eq!(q["sessions"][0]["active_ms"], 840000);
    assert_eq!(q["sessions"][1]["active_ms"], 480000);
    assert!(!q.to_string().contains("runs"));
    // Then the same result is readable in the terminal and safe to paste as Markdown.
    let plain = text(&home, &["--quarter", "2026-Q2"]);
    assert!(plain.contains("Poppo | UI") && plain.contains("14:00"));
    let md = text(&home, &["--quarter", "2026-Q2", "--markdown"]);
    assert!(md.contains("2026-Q2") && md.contains(r"Poppo \| UI") && md.contains("14:00"));
}

#[test]
fn invalid_or_conflicting_quarters_are_rejected() {
    let home = history();
    for bad in [
        "2026-Q0",
        "2026-Q5",
        "26-Q1",
        "2026-Q12",
        "2026-04-01",
        "2026-Q1x",
    ] {
        assert_eq!(report(&home, &["--quarter", bad]).status.code(), Some(2));
    }
    for extra in [["--date", "2026-04-01"], ["--started-ms", "1"]] {
        assert_eq!(
            report(
                &home,
                &["--quarter", "2026-Q2", "--markdown", extra[0], extra[1]]
            )
            .status
            .code(),
            Some(2)
        );
    }
}

#[test]
fn old_working_markers_have_unknown_duration_even_alongside_measured_runs() {
    // Given a legacy observation with no end, in a round which also has timed runs
    let home = history();
    let path = home.path().join("state.json");
    let mut data: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    data["history"][1]["agents"]["working"] = json!([
        {"session_id":"session:legacy","app":"Codex","record_id":"old","block_id":"x","at_ms":1234},
        {"session_id":"session:a","app":"Codex","record_id":"other","block_id":"y","at_ms":1234}
    ]);
    std::fs::write(path, data.to_string()).unwrap();
    let q: Value = serde_json::from_str(&text(&home, &["--quarter", "2026-Q2", "--json"])).unwrap();
    assert_eq!(q["sessions"][2]["session_id"], "session:legacy");
    assert_eq!(q["sessions"][2]["active_ms"], Value::Null);
    assert_eq!(q["sessions"][0]["partial"], true);
    assert_eq!(q["sessions_incomplete"], true);
    let empty: Value =
        serde_json::from_str(&text(&home, &["--quarter", "2026-Q3", "--json"])).unwrap();
    assert_eq!(empty["days"], json!({}));
    assert_eq!(empty["sessions"], json!([]));
}
