use super::*;
use crate::timer::{Action, Mode, State};
use jiff::Timestamp;
use serde_json::json;

// Exercise the real subscription, file lock and saved observation in a
// child process so the user's CLI path and timer are never touched.
#[test]
fn monitor_starts_and_records_the_triggering_pane() {
    if std::env::var_os("POPPO_TEST_EVENT").is_none() {
        let dir = tempfile::tempdir().unwrap();
        let name = std::thread::current().name().unwrap().to_owned();
        let mut block = event("working", 1000);
        block["creator_name"] = "com.superlogical.terminal".into();
        let line = json!({"type":"session_event","payload":{"session_id":"session:a",
            "event":{"type":"block_event","payload":block}}});
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name])
            .env_clear()
            .envs(std::env::vars_os().filter(|(key, _)| key == "LLVM_PROFILE_FILE"))
            .env("HOME", dir.path())
            .env("POPPO_HOME", dir.path())
            .env("POPPO_TEST_EVENT", line.to_string())
            .env(
                "REX_BIN",
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events"),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let saved: State =
            serde_json::from_slice(&std::fs::read(dir.path().join("state.json")).unwrap()).unwrap();
        let timer = saved.timer.unwrap();
        let origin = timer.timeline.origin.unwrap();
        assert!(origin.kind == OriginKind::Working);
        assert_eq!(origin.session_id, "session:a");
        assert_eq!(origin.block_id, "block:a");
        assert!(timer.agents.observed);
        let work = timer.agents.working.iter().next().unwrap();
        assert_eq!(work.app, "Codex");
        assert_eq!(work.at_ms, timer.started_ms);
        return;
    }
    assert_eq!(
        std::env::var("REX_BIN").unwrap(),
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events")
    );
    let home = std::env::var("POPPO_HOME").unwrap();
    assert_eq!(std::env::var("HOME").unwrap(), home);
    let mut state = State::default();
    state.config.scope = "session:a".into();
    state.config.auto_start = true;
    std::fs::write(
        Path::new(&home).join("state.json"),
        serde_json::to_vec(&state).unwrap(),
    )
    .unwrap();
    let mut monitor = Monitor::default();
    monitor.refresh().unwrap();
    assert_eq!(monitor.scope, "session:a");
    assert!(monitor.auto_start);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !store::load()
        .unwrap()
        .unwrap()
        .timer
        .is_some_and(|t| !t.agents.working.is_empty())
    {
        assert!(Instant::now() < deadline, "Rex event was never recorded");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn unreachable_remote_keeps_local_work_and_retries_without_a_new_timer() {
    if std::env::var("POPPO_TEST_REMOTE").as_deref() != Ok("recover") {
        let dir = tempfile::tempdir().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env_clear()
            .envs(std::env::vars_os().filter(|(key, _)| key == "LLVM_PROFILE_FILE"))
            .env("HOME", dir.path())
            .env("POPPO_HOME", dir.path())
            .env("POPPO_TEST_REMOTE", "recover")
            .env(
                "REX_BIN",
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/rex-events"),
            )
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        return;
    }
    let dir = std::path::PathBuf::from(std::env::var_os("POPPO_HOME").unwrap());
    assert_eq!(std::env::var_os("HOME").unwrap(), dir);
    let attempts = || {
        std::fs::read_to_string(dir.join("attempts"))
            .unwrap()
            .lines()
            .count()
    };
    let before = store::update(Some(Action::Quick))
        .unwrap()
        .state
        .timer
        .unwrap()
        .started_ms;
    let mut monitor = Monitor::default();
    monitor.refresh().unwrap();
    let timer = || store::load().unwrap().unwrap().timer.unwrap();
    assert_eq!(timer().active(Timestamp::now().as_millisecond()), Some(1));
    assert_eq!(timer().agents.unavailable_hosts, ["lab"]);
    // A normal reconciliation while the host is cooling down must not
    // launch another SSH process or turn missing work into a zero count.
    std::fs::write(dir.join("connected"), "").unwrap();
    monitor.last_full = None;
    monitor.refresh().unwrap();
    assert_eq!(attempts(), 1);
    assert_eq!(timer().agents.unavailable_hosts, ["lab"]);
    // Explicit refresh bypasses the wait and recovers the same timer.
    store::scan().unwrap();
    let current = timer();
    let now = Timestamp::now().as_millisecond();
    assert_eq!(current.started_ms, before);
    assert_eq!(current.active(now), Some(2));
    assert_eq!(current.remote_active(now), Some(1));
    assert!(current.agents.unavailable_hosts.is_empty());
    monitor.last_full = None;
    monitor.refresh().unwrap();
    assert!(timer().agents.unavailable_hosts.is_empty());
    assert!(monitor.streams.contains_key("lab"));

    // Force another outage. Advancing only this host's deadline must
    // restart observation automatically without affecting local work.
    std::fs::remove_file(dir.join("connected")).unwrap();
    monitor.last_full = None;
    monitor.refresh().unwrap();
    assert_eq!(timer().agents.unavailable_hosts, ["lab"]);
    std::fs::write(dir.join("connected"), "").unwrap();
    monitor.retries.get_mut("lab").unwrap().at = Instant::now();
    monitor.refresh().unwrap();
    assert!(monitor.retries.is_empty());
    assert_eq!(
        timer().remote_active(Timestamp::now().as_millisecond()),
        Some(1)
    );
    assert_eq!(timer().started_ms, before);
}

#[test]
fn remote_backoff_is_bounded_and_resets_after_recovery() {
    let now = Instant::now();
    let mut previous = None;
    for seconds in [60, 120, 240, 300, 300] {
        let retry = Retry::failed(previous.as_ref(), now);
        assert_eq!(retry.at, now + Duration::from_secs(seconds));
        previous = Some(retry);
    }
    assert_eq!(Retry::failed(None, now).delay, Duration::from_secs(60));
}

fn event(status: &str, at: i64) -> Value {
    json!({
        "name":"program_status_changed", "block_id":"block:a",
        "payload":{"record":{"id":"child","state":status,"app":"codex",
            "updated_at": Timestamp::from_millisecond(at).unwrap().to_string()}}
    })
}

fn deliver(launches: &mut Launches, state: &mut State, block: &Value, now: i64) -> bool {
    let Some((origin, reported)) = launches.request("session:a", block) else {
        return false;
    };
    state
        .start_for_agent(&origin.session_id, reported, now)
        .unwrap()
}

#[test]
fn delayed_working_cannot_undo_a_manual_stop() {
    for reported in [1999, 2000, 2001] {
        // Given a focus stopped at 2000 ms, when a Working event arrives late,
        // only a new turn strictly after that boundary may start a focus.
        let mut state = State::default();
        state.config.auto_start = true;
        state.apply(Action::Quick, 1000).unwrap();
        state.apply(Action::Stop { note: None }, 2000).unwrap();
        let started = deliver(
            &mut Launches::default(),
            &mut state,
            &event("working", reported),
            3000,
        );
        assert_eq!(started, reported > 2000, "report at {reported}");
        assert_eq!(
            state.timer.as_ref().map(|t| t.started_ms),
            started.then_some(3000)
        );
        assert_eq!(state.history.len(), 1);
    }
}

#[test]
#[ignore = "requires Quint, its Rust evaluator and Lean 4"]
fn replay_quint_rex_start() {
    let cases = ["delayedTest", "progressTest", "pausedTest", "breakTest"];
    crate::quint::replay("rex_start", &cases, |case, steps| {
        let mut state = State::default();
        state.config.auto_start = true;
        let mut launches = Launches::default();
        let mut inputs = Vec::new();
        let mut results = Vec::new();
        let mut cutoff = 0;
        for (index, step) in steps.iter().enumerate() {
            let i = index + 1;
            let now = 1000 * i as i64;
            let op: u8 = step["op"]["#bigint"].as_str().unwrap().parse().unwrap();
            let at = match op {
                7 => cutoff - 1,
                8 => cutoff,
                9 => now - 1,
                _ => now,
            };
            inputs.push((op, at));
            let mut started = false;
            let action = match op {
                1 => Some(Action::Quick),
                2 => Some(Action::Pause),
                3 => Some(Action::Resume),
                4 => Some(Action::Stop { note: None }),
                5 => Some(Action::Complete),
                6..=9 => {
                    let status = if op == 6 { "done" } else { "working" };
                    started = deliver(&mut launches, &mut state, &event(status, at), now);
                    None
                }
                _ => panic!("unexpected event {op}"),
            };
            if let Some(action) = action {
                state.apply(action, now).unwrap();
                if matches!(op, 4 | 5) {
                    cutoff = now;
                }
            }
            let phase = match &state.timer {
                None => 0,
                Some(t) if t.mode == Mode::Break => 3,
                Some(t) if t.since_ms.is_none() => 2,
                Some(t) if t.mode == Mode::Focus => 1,
                _ => panic!("unexpected timer in {case}"),
            };
            assert_eq!(step["started"], started, "{case} step {i}");
            assert_eq!(
                step["phase"]["#bigint"],
                phase.to_string(),
                "{case} step {i}"
            );
            results.push((
                phase,
                started,
                state.history.last().map_or(0, |e| e.ended_ms),
            ));
        }
        crate::quint::check_lean(
            case,
            include_str!("../../../lean/RexStart.lean"),
            format!("RexStart.replay {inputs:?} = {results:?}"),
        );
    });
}
