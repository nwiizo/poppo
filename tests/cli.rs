use std::process::{Command, Output};
use tempfile::TempDir;

fn app(home: &TempDir) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_poppo"));
    cmd.env_clear()
        .envs(std::env::vars_os().filter(|(key, _)| key == "LLVM_PROFILE_FILE"))
        .env("HOME", home.path())
        .env("REX_BIN", home.path().join("offline"));
    cmd
}

fn ok(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn log_location_follows_the_selected_home_and_keeps_status_clean() {
    let home = TempDir::new().unwrap();
    let default = ok(app(&home).arg("logs").output().unwrap());
    assert_eq!(
        std::path::Path::new(default.trim()),
        home.path().join("Library/Logs/Poppo/poppo.jsonl")
    );
    let custom = ok(app(&home)
        .env("POPPO_HOME", home.path())
        .arg("logs")
        .output()
        .unwrap());
    assert_eq!(
        std::path::Path::new(custom.trim()),
        home.path().join("logs/poppo.jsonl")
    );
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn linked_cli_reads_the_same_login_status_as_its_app() {
    let home = TempDir::new().unwrap();
    let contents = home.path().join("Poppo.app/Contents");
    let binary = contents.join("MacOS/poppo");
    std::fs::create_dir_all(binary.parent().unwrap()).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_poppo"), &binary).unwrap();
    std::fs::write(
        contents.join("Info.plist"),
        include_str!("../macos/Info.plist").replace("com.nwiizo.poppo", "com.nwiizo.poppo.test"),
    )
    .unwrap();
    let link = home.path().join("poppo");
    std::os::unix::fs::symlink(&binary, &link).unwrap();
    let status = |path: &std::path::Path| {
        ok(Command::new(path)
            .env_clear()
            .envs(std::env::vars_os().filter(|(key, _)| key == "LLVM_PROFILE_FILE"))
            .env("HOME", home.path())
            .arg("login")
            .output()
            .unwrap())
    };
    let direct = status(&binary);
    assert_ne!(direct.trim(), "unavailable");
    assert_eq!(status(&link), direct);
}

#[cfg(target_os = "macos")]
#[test]
fn login_requires_a_bundle_and_never_changes_the_timer() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| app(&home).args(args).output().unwrap();
    assert_eq!(ok(run(&["login"])).trim(), "unavailable");
    for value in ["on", "off"] {
        let result = run(&["login", value]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Poppo.app"));
    }
    assert_eq!(run(&["login", "invalid"]).status.code(), Some(2));
    assert_eq!(std::fs::read_dir(home.path()).unwrap().count(), 0);
}

#[test]
fn markdown_exports_a_live_timer_and_finished_history_separately() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| ok(app(&home).args(args).output().unwrap());
    run(&["track", "off"]);
    run(&["start", "設計 | <test>", "--minutes", "10"]);
    run(&["pause"]);
    let live = run(&["status", "--markdown"]);
    assert!(live.starts_with("# Poppo"));
    assert!(
        live.contains("一時停止中") && live.contains("設計 \\| &lt;test&gt;"),
        "{live}"
    );
    run(&["resume"]);
    run(&["stop", "--note", "private memo"]);
    run(&["start", "実装", "--flow"]);
    let day = run(&["report", "--markdown"]);
    assert!(
        day.contains("途中終了") && day.contains("計測中") && day.contains("実装"),
        "{day}"
    );
    assert!(!day.contains("private memo"));
    let report: serde_json::Value = serde_json::from_str(&run(&["report", "--json"])).unwrap();
    assert_eq!(report["entries"].as_array().unwrap().len(), 1);
    let id = report["entries"][0]["started_ms"].to_string();
    let one = run(&["report", "--markdown", "--started-ms", &id]);
    assert!(one.contains("設計") && !one.contains("実装"));
    assert!(
        app(&home)
            .args(["report", "--json", "--markdown"])
            .output()
            .unwrap()
            .status
            .code()
            == Some(2)
    );
    assert!(
        !app(&home)
            .args(["report", "--markdown", "--started-ms", "1"])
            .output()
            .unwrap()
            .status
            .success()
    );
    run(&["language", "en"]);
    assert!(run(&["status", "--markdown"]).contains("Running"));
    run(&["stop"]);
    assert!(run(&["status", "--markdown"]).contains("Ready"));
}

#[test]
fn one_timer_across_panes() {
    // Given a user who started writing in a Rex pane
    let home = TempDir::new().unwrap();
    let start = ok(app(&home)
        .env("REX_BLOCK", "block:first")
        .args(["start", "記事の続き", "--minutes", "40"])
        .output()
        .unwrap());
    assert!(start.contains("40:00") && start.contains("記事の続き"));
    // When a different pane tries to start a break
    let other = app(&home)
        .env("REX_BLOCK", "block:other")
        .arg("break")
        .output()
        .unwrap();
    // Then the timer survives, even after a pause and restart
    assert!(!other.status.success());
    assert!(ok(app(&home).arg("pause").output().unwrap()).contains("一時停止"));
    assert!(ok(app(&home).arg("resume").output().unwrap()).contains("記事の続き"));
    ok(app(&home)
        .args(["stop", "--note", "図から再開"])
        .output()
        .unwrap());
    assert!(ok(app(&home).arg("status").output().unwrap()).contains("図から再開"));
    assert!(ok(app(&home).arg("report").output().unwrap()).contains("記事の続き"));
}

#[test]
fn standalone_without_rex() {
    // Given an isolated home without Rex
    let home = TempDir::new().unwrap();
    // When running a flow session, review, and a long break
    for (args, expected) in [
        (&["start", "設計", "--flow"][..], "Flow"),
        (&["review"][..], "レビュー"),
        (&["break", "--long"][..], "15:00"),
    ] {
        // Then the local timer works independently
        assert!(ok(app(&home).args(args).output().unwrap()).contains(expected));
        ok(app(&home).arg("stop").output().unwrap());
    }
    assert!(
        !app(&home)
            .args(["start", "x", "-m", "0"])
            .status()
            .unwrap()
            .success()
    );
    assert!(!app(&home).arg("inbox").output().unwrap().status.success());
}

#[test]
fn break_scan_reports_offline_without_charging_focus_time() {
    let home = TempDir::new().unwrap();
    ok(app(&home).arg("break").output().unwrap());
    ok(app(&home).arg("scan").output().unwrap());
    let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
    let status: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(status["ongoing"]["missed"], true);
    assert!(status["active"].is_null());
    assert_eq!(status["timer"]["agents"]["working"], serde_json::json!([]));
    ok(app(&home).args(["track", "off"]).output().unwrap());
    let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
    let status: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert!(status["ongoing"].is_null());
}

#[test]
fn round_inbox_distinguishes_missing_reports_and_preserves_saved_work() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        app(&home)
            .env("POPPO_HOME", home.path())
            .args(args)
            .output()
            .unwrap()
    };
    let file = home.path().join("state.json");
    let work = |at, id: &str| serde_json::json!({"app":"Codex","session_id":"session:a","block_id":"block:p","record_id":id,"at_ms":at,"title":"通知の調整"});
    let data = serde_json::json!({"timer":null,"tasks":[],"note":"","history":[
        {"mode":"Flow","task":"実装","started_ms":1000,"ended_ms":6000,"elapsed_ms":5000,"completed":false,
         "agents":{"observed":true,"working":[work(1000,""),work(2000,"child"),work(3000,"")],
                   "names":{"block:p":"Poppo を構築する"}}},
        {"mode":"Break","task":"休憩","started_ms":6000,"ended_ms":9000,"elapsed_ms":3000,"completed":false}
    ]});
    std::fs::write(&file, data.to_string()).unwrap();
    let last = run(&["inbox", "--last"]);
    assert!(
        last.status.success(),
        "{}",
        String::from_utf8_lossy(&last.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&last.stdout).unwrap();
    assert_eq!(report["started_ms"], 1000);
    assert_eq!(report["items"].as_array().unwrap().len(), 2);
    assert_eq!(report["items"][0]["state"], "unavailable");
    assert_eq!(report["items"][0]["recorded_name"], "Poppo を構築する");
    assert_eq!(report["unavailable"], 2);
    let filtered: serde_json::Value =
        serde_json::from_str(&ok(run(&["inbox", "--started-ms", "1000", "--pending"]))).unwrap();
    assert_eq!(filtered["items"], serde_json::json!([]));
    assert_eq!(filtered["unavailable"], 2);
    assert!(!run(&["inbox", "--current"]).status.success());
    assert!(!run(&["inbox", "--started-ms", "6000"]).status.success());
    assert_eq!(
        run(&["inbox", "--session", "all", "--last"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["inbox", "--current", "--last"]).status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["inbox", "--last", "--started-ms", "1000"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), data.to_string());
    ok(run(&["start", "--flow"]));
    let current: serde_json::Value =
        serde_json::from_str(&ok(run(&["inbox", "--current"]))).unwrap();
    assert_eq!(current["items"], serde_json::json!([]));
    assert_ne!(current["started_ms"], 1000);
    ok(run(&["track", "off"]));
    assert!(!run(&["inbox", "--last"]).status.success());
}

#[test]
fn sessions_retains_local_work_and_diagnoses_remote_failures_without_private_details() {
    let home = TempDir::new().unwrap();
    let list = |mode: &str| {
        let raw = ok(app(&home)
            .env(
                "REX_BIN",
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events"),
            )
            .env("POPPO_TEST_REMOTE", mode)
            .arg("sessions")
            .output()
            .unwrap());
        assert!(!raw.contains("PRIVATE_MACHINE"));
        serde_json::from_str::<serde_json::Value>(&raw).unwrap()
    };
    // Given a registered host without a route, the local session stays usable.
    let down = list("unreachable");
    assert_eq!(down["sessions"][0]["session_id"], "session:desk");
    assert_eq!(down["unavailable_hosts"], serde_json::json!(["lab"]));
    let issue = &down["remote_issues"]["lab"];
    assert_eq!(issue["reason"], "network_unreachable");
    assert_eq!(issue["exit_code"], 4);
    assert!(issue["elapsed_ms"].is_number());

    // When a cold connection needs more than two seconds, return both sessions.
    let ready = list("slow");
    assert_eq!(ready["sessions"][1]["session_id"], "session:remote@lab");
    assert!(ready.get("remote_issues").is_none());
    assert!(ready.get("unavailable_hosts").is_none());
}

#[test]
fn session_scan_keeps_empty_panes_and_falls_back_on_an_incomplete_reply() {
    let home = TempDir::new().unwrap();
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events");
    let run = |batch: &str, blocks: &str| {
        let output = ok(app(&home)
            .env("REX_BIN", fixture)
            .env("POPPO_TEST_BATCH", batch)
            .env("POPPO_TEST_BLOCKS", blocks)
            .args(["inbox", "--session", "session:test"])
            .output()
            .unwrap());
        serde_json::from_str::<serde_json::Value>(&output).unwrap()
    };
    let batch = r#"{"blocks":[
        {"block_id":"block:a","creator_name":"com.superlogical.terminal","label":"API","poppo_status":{"records":[{"app":"codex","state":"working"}]}},
        {"block_id":"block:b","creator_name":"com.superlogical.terminal","poppo_status":{"records":{}}},
        {"block_id":"block:c","creator_name":"other"}
    ]}"#;
    let result = run(batch, "");
    assert_eq!(result["unavailable"], 0);
    assert_eq!(result["items"].as_array().unwrap().len(), 1);
    assert_eq!(result["items"][0]["label"], "API");
    assert_eq!(result["items"][0]["state"], "working");

    let legacy = r#"{"blocks":[{"block_id":"block:a","creator_name":"com.superlogical.terminal","label":"API"}]}"#;
    assert_eq!(run("unsupported", legacy), result);
    assert_eq!(run(legacy, legacy), result);
    let malformed = batch.replace("\"records\":{}", "\"records\":{\"unexpected\":1}");
    assert_eq!(run(&malformed, legacy), result);
}

#[test]
fn starting_and_rescanning_capture_the_same_working_panes_once() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        ok(app(&home)
        .env("REX_BIN", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events"))
        .env("POPPO_TEST_BATCH", r#"{"blocks":[
          {"block_id":"block:a","creator_name":"com.superlogical.terminal","label":"API","poppo_status":{"records":[{"id":"agent","app":"codex","state":"working"}]}},
          {"block_id":"block:b","creator_name":"com.superlogical.terminal","label":"UI","poppo_status":{"records":[{"id":"agent","app":"claude","state":"working"}]}},
          {"block_id":"block:c","creator_name":"com.superlogical.terminal","poppo_status":{"records":{}}}
        ]}"#)
        .args(args).output().unwrap())
    };
    run(&["track", "session:test"]);
    run(&["start", "--flow"]);
    for _ in 0..2 {
        let report: serde_json::Value = serde_json::from_str(&run(&["status", "--json"])).unwrap();
        assert_eq!(report["active"], 2);
        let agents = &report["timer"]["agents"];
        assert_eq!(agents["missed"], false);
        assert_eq!(agents["panes"]["block:a"], "API");
        assert_eq!(agents["panes"]["block:b"], "UI");
        assert_eq!(agents["sessions"]["session:test"], "Project");
        run(&["scan"]);
    }
}

#[test]
fn missing_rex_never_looks_like_an_empty_inbox() {
    let home = TempDir::new().unwrap();
    let out = app(&home)
        .env("REX_BIN", home.path().join("absent"))
        .args(["inbox", "--session", "session:test"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Rex CLI"));
}

#[test]
fn concurrent_starts_do_not_overwrite_each_other() {
    let home = TempDir::new().unwrap();
    let a = app(&home)
        .args(["start", "A"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let b = app(&home).args(["start", "B"]).output().unwrap();
    assert_ne!(
        a.wait_with_output().unwrap().status.success(),
        b.status.success()
    );
}

#[test]
fn concurrent_saves_keep_all_updates_and_the_paused_history() {
    let home = TempDir::new().unwrap();
    let command = || {
        let mut cmd = app(&home);
        cmd.env("POPPO_HOME", home.path());
        cmd
    };
    for args in [
        &["track", "off"][..],
        &["start", "first"],
        &["stop"],
        &["start", "second"],
        &["pause"],
    ] {
        ok(command().args(args).output().unwrap());
    }
    let file = home.path().join("state.json");
    let read =
        || serde_json::from_slice::<serde_json::Value>(&std::fs::read(&file).unwrap()).unwrap();
    let mut before = read();
    // Exercise several buffer flushes while the CLI writers contend for the lock.
    before["history"] = vec![before["history"][0].clone(); 512].into();
    std::fs::write(&file, serde_json::to_vec(&before).unwrap()).unwrap();
    let writers: Vec<_> = (0..8)
        .map(|i| {
            command()
                .args(["task", &format!("job-{i}")])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    for writer in writers {
        ok(writer.wait_with_output().unwrap());
    }
    let after = read();
    assert_eq!(after["timer"], before["timer"]);
    assert_eq!(after["history"], before["history"]);
    let tasks = after["tasks"].as_array().unwrap();
    for i in 0..8 {
        assert!(tasks.iter().any(|t| t["name"] == format!("job-{i}")));
    }
}

#[test]
fn broken_state_is_not_overwritten() {
    let home = TempDir::new().unwrap();
    let file = home.path().join("state.json");
    std::fs::write(&file, "{").unwrap();
    let out = app(&home)
        .env("POPPO_HOME", home.path())
        .args(["start", "A"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(std::fs::read_to_string(file).unwrap(), "{");
}

#[test]
fn invalid_saved_settings_never_replace_the_timer_or_its_history() {
    let home = TempDir::new().unwrap();
    let path = home.path().join("state.json");
    let run = |args: &[&str]| {
        app(&home)
            .env("POPPO_HOME", home.path())
            .args(args)
            .output()
            .unwrap()
    };
    // Given a valid legacy file, omitted settings still use their defaults.
    std::fs::write(&path, r#"{"note":"","history":[]}"#).unwrap();
    ok(run(&["track", "off"]));
    ok(run(&["quick"]));
    ok(run(&["stop"]));
    ok(run(&["quick"]));
    let valid = std::fs::read(&path).unwrap();
    for (field, value) in [
        ("focus_minutes", serde_json::json!(0)),
        ("short_break_minutes", serde_json::json!(181)),
        ("long_break_every", serde_json::json!(0)),
        ("break_volume", serde_json::json!(101)),
        ("scope", serde_json::json!("not a session")),
    ] {
        let mut state: serde_json::Value = serde_json::from_slice(&valid).unwrap();
        state["config"][field] = value;
        let bad = state.to_string();
        std::fs::write(&path, &bad).unwrap();
        // When a reader or a writer sees an invalid setting, neither may use it.
        for args in [&["status", "--json"][..], &["stop"]] {
            let out = run(args);
            assert_eq!(out.status.code(), Some(1), "{field} {args:?}");
            assert!(out.stdout.is_empty());
            let message = String::from_utf8(out.stderr).unwrap();
            assert!(
                message.contains("state.json") && message.contains(field),
                "{message}"
            );
            assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
        }
    }
    std::fs::write(&path, valid).unwrap();
    ok(run(&["stop"]));
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(saved["history"].as_array().unwrap().len(), 2);
}

#[test]
fn break_deadlines_start_one_focus_even_after_sleep_and_can_opt_out() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        ok(app(&home)
            .env("POPPO_HOME", home.path())
            .args(args)
            .output()
            .unwrap())
    };
    let status = || serde_json::from_str::<serde_json::Value>(&run(&["status", "--json"])).unwrap();
    let expire_rest = || {
        run(&["break", "--minutes", "1"]);
        let path = home.path().join("state.json");
        let mut data: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let start = jiff::Timestamp::now().as_millisecond() - 7_200_000;
        data["timer"]["since_ms"] = start.into();
        data["timer"]["started_ms"] = start.into();
        std::fs::write(path, data.to_string()).unwrap();
    };
    run(&["settings", "--focus", "13"]);
    expire_rest();
    let active = status();
    assert_eq!(active["timer"]["mode"], "Focus");
    assert_eq!(active["timer"]["limit_ms"], 780_000);
    assert_eq!(active["timer"]["agents"]["missed"], true);
    assert_eq!(
        active["timer"]["started_ms"],
        status()["timer"]["started_ms"]
    );
    let data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(home.path().join("state.json")).unwrap()).unwrap();
    assert_eq!(data["history"].as_array().unwrap().len(), 1);
    assert_eq!(data["history"][0]["elapsed_ms"], 60_000);
    run(&["stop"]);
    run(&["settings", "--auto-focus", "false"]);
    expire_rest();
    assert!(status()["timer"].is_null());
}

#[test]
fn quick_start_remembers_the_selected_task_across_breaks() {
    // Given a selected task and a custom focus length
    let home = TempDir::new().unwrap();
    ok(app(&home)
        .args(["task", "原稿", "--estimate", "2"])
        .output()
        .unwrap());
    ok(app(&home)
        .args(["select", "原稿", "--minutes", "40"])
        .output()
        .unwrap());
    // When starting and stopping from the quick menu's command path
    for args in [
        &["quick"][..],
        &["pause"],
        &["resume"],
        &["stop"],
        &["break"],
        &["stop"],
    ] {
        ok(app(&home).args(args).output().unwrap());
    }
    // Then the next focus uses the same task, until the task is completed
    let next = ok(app(&home).arg("quick").output().unwrap());
    assert!(next.contains("原稿") && next.contains("40:00"));
    ok(app(&home).arg("stop").output().unwrap());
    ok(app(&home).args(["done", "原稿"]).output().unwrap());
    assert!(!ok(app(&home).arg("quick").output().unwrap()).contains("原稿"));
}

#[test]
fn focus_and_flow_distinguish_missing_observations_from_idle() {
    let home = TempDir::new().unwrap();
    for args in [&["start", "x"][..], &["start", "x", "--flow"]] {
        ok(app(&home).args(args).output().unwrap());
        ok(app(&home)
            .env("REX_BIN", home.path().join("offline"))
            .arg("scan")
            .output()
            .unwrap());
        ok(app(&home).arg("stop").output().unwrap());
    }
    let report = ok(app(&home).args(["report", "--json"]).output().unwrap());
    let day: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(day["entries"].as_array().unwrap().len(), 2);
    for e in day["entries"].as_array().unwrap() {
        assert_eq!(e["agents"]["missed"], true);
        assert_eq!(e["agents"]["observed"], false);
    }
}

#[test]
fn no_input_needed_for_focus_or_flow() {
    let home = TempDir::new().unwrap();
    for (args, label) in [(&["start"][..], "集中"), (&["start", "--flow"], "Flow")] {
        ok(app(&home).args(args).output().unwrap());
        let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
        let value: serde_json::Value = serde_json::from_str(&status).unwrap();
        assert!(value["timer"]["task"].as_str().unwrap().starts_with(label));
        assert_eq!(value["tasks"], serde_json::json!([]));
        ok(app(&home).arg("stop").output().unwrap());
    }
}

#[test]
fn language_persists_and_changes_status_and_report() {
    let home = TempDir::new().unwrap();
    ok(app(&home).args(["language", "en"]).output().unwrap());
    assert!(ok(app(&home).arg("status").output().unwrap()).contains("Ready"));
    assert!(ok(app(&home).arg("start").output().unwrap()).contains("Focus"));
    ok(app(&home).arg("stop").output().unwrap());
    assert!(ok(app(&home).arg("report").output().unwrap()).contains("Today"));
    ok(app(&home).args(["language", "ja"]).output().unwrap());
    assert!(ok(app(&home).arg("status").output().unwrap()).contains("待機中"));
}

#[test]
fn right_click_toggles_pause_without_finishing_or_resetting() {
    let home = TempDir::new().unwrap();
    let toggle = || {
        ok(app(&home).arg("toggle").output().unwrap());
        serde_json::from_str::<serde_json::Value>(&ok(app(&home)
            .args(["status", "--json"])
            .output()
            .unwrap()))
        .unwrap()
    };
    let first = toggle();
    let paused = toggle();
    assert!(paused["timer"]["since_ms"].is_null());
    assert!(paused["timer"]["saved_ms"].as_i64().unwrap() > 0);
    let resumed = toggle();
    assert_eq!(first["timer"]["started_ms"], resumed["timer"]["started_ms"]);
    assert_eq!(paused["timer"]["saved_ms"], resumed["timer"]["saved_ms"]);
    assert!(resumed["timer"]["since_ms"].is_number());
    let day: serde_json::Value =
        serde_json::from_str(&ok(app(&home).args(["report", "--json"]).output().unwrap())).unwrap();
    assert_eq!(day["entries"], serde_json::json!([]));
}

#[test]
fn date_reports_filter_by_local_end_day_and_keep_legacy_history() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        app(&home)
            .env("POPPO_HOME", home.path())
            .env("TZ", "Asia/Tokyo")
            .args(args)
            .output()
            .unwrap()
    };
    let jan2 = "2026-01-02T00:01:00+09:00"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_millisecond();
    let entry = |task: &str, end: i64| {
        serde_json::json!({"mode":"Focus","task":task,"elapsed_ms":120000,
        "ended_ms":end,"completed":true})
    };
    let data = serde_json::json!({"timer":null,"note":"","history":[entry("昨日",jan2-120_000),entry("日付をまたぐ作業",jan2)]});
    std::fs::write(home.path().join("state.json"), data.to_string()).unwrap();
    ok(run(&["track", "off"]));
    ok(run(&["start", "進行中"]));
    let report = ok(run(&["report", "--date", "2026-01-02", "--markdown"]));
    assert!(
        report.contains("# Poppo · 2026-01-02") && report.contains("日付をまたぐ作業"),
        "{report}"
    );
    assert!(!report.contains("昨日") && !report.contains("進行中") && !report.contains("手動開始"));
    let day: serde_json::Value =
        serde_json::from_str(&ok(run(&["report", "--date", "2026-01-01", "--json"]))).unwrap();
    assert_eq!(day["completed"], 1);
    assert_eq!(day["entries"][0]["task"], "昨日");
    assert!(ok(run(&["report", "--date", "2026-01-03"])).contains("2026-01-03"));
    for bad in ["2026-02-30", "2026-01-01T12:00", "bad"] {
        assert!(!run(&["report", "--date", bad]).status.success());
    }
    assert!(
        !run(&[
            "report",
            "--date",
            "2026-01-01",
            "--markdown",
            "--started-ms",
            "2"
        ])
        .status
        .success()
    );
}

#[test]
fn pause_history_survives_resume_and_a_finish_while_paused() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| ok(app(&home).args(args).output().unwrap());
    run(&["track", "off"]);
    run(&["start", "作業", "--flow"]);
    run(&["pause"]);
    run(&["resume"]);
    run(&["pause"]);
    run(&["stop"]);
    let day: serde_json::Value = serde_json::from_str(&run(&["report", "--json"])).unwrap();
    let e = &day["entries"][0];
    assert_eq!(e["timeline"]["origin"]["kind"], "manual");
    let pauses = e["timeline"]["pauses"].as_array().unwrap();
    assert_eq!(pauses.len(), 2);
    assert_eq!(pauses[1]["ended_ms"], e["ended_ms"]);
    let total: i64 = pauses
        .iter()
        .map(|p| p["ended_ms"].as_i64().unwrap() - p["started_ms"].as_i64().unwrap())
        .sum();
    assert_eq!(
        total + e["elapsed_ms"].as_i64().unwrap(),
        e["ended_ms"].as_i64().unwrap() - e["started_ms"].as_i64().unwrap()
    );
    let report = run(&["report", "--markdown"]);
    assert!(
        report.contains("一時停止 2回") && report.contains("手動開始"),
        "{report}"
    );
}

#[test]
fn stop_if_idle_is_opt_in_and_reports_why_the_cycle_ended() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        ok(app(&home)
            .env("POPPO_HOME", home.path())
            .args(args)
            .output()
            .unwrap())
    };
    let read = |args: &[&str]| serde_json::from_str::<serde_json::Value>(&run(args)).unwrap();
    assert_eq!(read(&["settings"])["stop_if_idle"], false);
    run(&["settings", "--stop-if-idle", "true"]);
    let settings = read(&["settings", "--auto-start", "true"]);
    assert_eq!(settings["stop_if_idle"], true);
    assert_eq!(settings["auto_focus"], true);
    run(&["start", "--minutes", "1"]);
    let path = home.path().join("state.json");
    let mut data: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let start = jiff::Timestamp::now().as_millisecond() - 60_001;
    data["timer"]["since_ms"] = start.into();
    data["timer"]["started_ms"] = start.into();
    std::fs::write(path, data.to_string()).unwrap();
    assert!(read(&["status", "--json"])["timer"].is_null());
    let day = read(&["report", "--json"]);
    assert_eq!(day["entries"][0]["stopped_idle"], true);
    assert_eq!(day["entries"][0]["completed"], true);
    assert_eq!(day["entries"][0]["agents"]["missed"], true);
    assert!(run(&["report"]).contains("自動停止"));
    let markdown = run(&["report", "--markdown"]);
    assert!(
        markdown.contains("自動停止")
            && markdown.contains("未観測")
            && !markdown.contains("稼働なし"),
        "{markdown}"
    );
    assert_eq!(
        read(&["settings", "--stop-if-idle", "false"])["stop_if_idle"],
        false
    );
}

#[test]
fn rex_auto_start_is_opt_in_and_independent_of_break_auto_focus() {
    let home = TempDir::new().unwrap();
    let settings = |args: &[&str]| -> serde_json::Value {
        let raw = ok(app(&home).arg("settings").args(args).output().unwrap());
        serde_json::from_str(&raw).unwrap()
    };
    assert_eq!(settings(&[])["auto_start"], false);
    assert_eq!(settings(&["--auto-start", "true"])["auto_start"], true);
    assert_eq!(settings(&["--auto-focus", "false"])["auto_start"], true);
    assert_eq!(settings(&[])["auto_focus"], false);
    let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
    assert!(serde_json::from_str::<serde_json::Value>(&status).unwrap()["timer"].is_null());
    assert_eq!(settings(&["--auto-start", "false"])["auto_start"], false);
}

#[test]
fn settings_apply_to_next_timer_without_overwriting_running_time() {
    let home = TempDir::new().unwrap();
    ok(app(&home)
        .args(["settings", "--focus", "40", "--short", "7", "--every", "4"])
        .output()
        .unwrap());
    assert!(ok(app(&home).arg("quick").output().unwrap()).contains("40:00"));
    ok(app(&home)
        .args(["settings", "--focus", "10"])
        .output()
        .unwrap());
    let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
    let result: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(result["timer"]["limit_ms"], 2_400_000);
    assert_eq!(result["minutes"], 10);
    assert!(
        !app(&home)
            .args(["settings", "--short", "0"])
            .output()
            .unwrap()
            .status
            .success()
    );
    ok(app(&home).arg("stop").output().unwrap());
    assert!(ok(app(&home).arg("break").output().unwrap()).contains("07:00"));
}

#[test]
fn cli_start_attempts_a_snapshot_and_respects_tracking_off() {
    let home = TempDir::new().unwrap();
    let start = || {
        ok(app(&home)
            .env("REX_BIN", home.path().join("offline"))
            .arg("start")
            .output()
            .unwrap());
        let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
        serde_json::from_str::<serde_json::Value>(&status).unwrap()["timer"]["agents"]["missed"]
            .clone()
    };
    assert_eq!(start(), true);
    ok(app(&home).arg("stop").output().unwrap());
    ok(app(&home).args(["track", "off"]).output().unwrap());
    assert_eq!(start(), false);
}

#[test]
fn breaks_stay_silent_with_legacy_settings_and_keep_focus_volume() {
    let home = TempDir::new().unwrap();
    let run = |args: &[&str]| {
        app(&home)
            .env("POPPO_HOME", home.path())
            .args(args)
            .output()
            .unwrap()
    };
    ok(run(&["sound", "70"]));
    let file = home.path().join("state.json");
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    legacy["config"]["break_volume"] = 91.into();
    std::fs::write(&file, legacy.to_string()).unwrap();
    for args in [&["break"][..], &["break", "--long"]] {
        ok(run(args));
        let raw = ok(run(&["settings"]));
        let settings: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(settings["volume"], 70);
        assert_eq!(settings["break_volume"], 0);
        ok(run(&["stop"]));
    }
    ok(run(&["sound", "0", "--breaks"]));
    assert!(!run(&["sound", "18", "--breaks"]).status.success());
    let settings: serde_json::Value = serde_json::from_str(&ok(run(&["settings"]))).unwrap();
    assert_eq!(settings["volume"], 70);
}

#[test]
fn initial_free_task_is_replaced_without_fabricating_activity() {
    let home = TempDir::new().unwrap();
    let file = home.path().join("state.json");
    let now = jiff::Timestamp::now().as_millisecond();
    let old = serde_json::json!({"tasks":[{"name":"フリータスク","done":false,"estimate":0}],
        "selected":"フリータスク","timer":null,"note":"",
        "history":[{"mode":"Focus","task":"フリータスク","elapsed_ms":90_000,"ended_ms":now,"completed":false}]});
    std::fs::write(&file, old.to_string()).unwrap();
    let report = ok(app(&home)
        .env("POPPO_HOME", home.path())
        .args(["report", "--json"])
        .output()
        .unwrap());
    assert!(!report.contains("フリータスク"));
    let day: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(day["entries"][0]["task"], "Working 未記録");
    assert_eq!(day["entries"][0]["agents"]["observed"], false);
    let start = ok(app(&home)
        .env("POPPO_HOME", home.path())
        .arg("quick")
        .output()
        .unwrap());
    assert!(!start.contains("フリータスク"));
}

#[test]
fn manual_completion_counts_once_and_only_saves_elapsed_time() {
    let home = TempDir::new().unwrap();
    ok(app(&home).arg("quick").output().unwrap());
    ok(app(&home).arg("complete").output().unwrap());
    let status = ok(app(&home).args(["status", "--json"]).output().unwrap());
    let status: serde_json::Value = serde_json::from_str(&status).unwrap();
    assert_eq!(status["timer"]["mode"], "Break");
    assert!(
        !app(&home)
            .arg("complete")
            .output()
            .unwrap()
            .status
            .success()
    );
    let report = ok(app(&home).args(["report", "--json"]).output().unwrap());
    let day: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(day["completed"], 1);
    let entry = &day["entries"][0];
    assert_eq!(entry["manual"], true);
    assert_eq!(entry["completed"], true);
    assert!(entry["elapsed_ms"].as_i64().unwrap() < 25 * 60_000);
}
