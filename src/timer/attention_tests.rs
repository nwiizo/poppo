use super::*;
use serde_json::{Value, json};

fn work(id: &str, at_ms: i64) -> Working {
    Working {
        at_ms,
        session_id: "session:a@lab".into(),
        block_id: format!("block:{id}"),
        record_id: String::new(),
        app: "Codex".into(),
        title: id.into(),
    }
}
fn observe(s: &mut State, now: i64, active: &[&str], reports: &[(&str, ReportState)]) {
    let sample = Agents {
        observed: true,
        working: active.iter().map(|id| work(id, now)).collect(),
        reports: reports
            .iter()
            .map(|(id, kind)| (work(id, now), *kind))
            .collect(),
        ..Default::default()
    };
    let since = s.observing_since(now).unwrap();
    assert!(s.observe(since, sample, Source::Snapshot(now), now));
}
fn state(s: &State) -> Value {
    serde_json::to_value(s).unwrap()
}

#[test]
fn returning_from_break_separates_pending_new_and_continuing_work() {
    // Given one report completed before the break and three active panes
    let mut s = State::default();
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1100, &["a", "b", "c", "old"], &[]);
    observe(
        &mut s,
        1500,
        &["a", "b", "c"],
        &[("old", ReportState::Done)],
    );
    s.apply(Action::Complete, 2000).unwrap();
    // When b asks permission, c completes and snapshots repeat
    let changes = [
        ("b", ReportState::Permission),
        ("c", ReportState::Done),
        ("old", ReportState::Done),
    ];
    observe(&mut s, 2500, &["a"], &changes);
    observe(&mut s, 2600, &["a"], &changes);
    s.expire(302000).unwrap();
    observe(&mut s, 302001, &["a"], &changes);
    // Then the old completion stays in review but is not new
    let q = state(&s)["attention"].clone();
    assert_eq!(q["reviews"].as_array().map(Vec::len), Some(2));
    assert_eq!(q["pending"].as_array().unwrap().len(), 1);
    assert_eq!(q["reviews"][1]["during_break"], true);
    assert_ne!(q["reviews"][0]["during_break"], true);
    s.apply(
        serde_json::from_value(json!({"op":"reviewed","id":2})).unwrap(),
        302002,
    )
    .unwrap();
    let mut restored: State = serde_json::from_value(state(&s)).unwrap();
    observe(&mut restored, 302003, &["a"], &changes);
    assert_eq!(
        state(&restored)["attention"]["reviews"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    observe(&mut restored, 302004, &["b", "c"], &[]);
    observe(&mut restored, 302005, &["b"], &[("c", ReportState::Done)]);
    let q = state(&restored)["attention"].clone();
    assert_eq!(q["reviews"][1]["id"], 3);
    assert_eq!(q["pending"], json!([]));
}
#[test]
fn smart_restart_waits_for_confirmed_work_and_never_restarts_twice() {
    let mut s: State = serde_json::from_value(
        json!({"config":{"resume_on_work":true},"history":[],"note":"","timer":null}),
    )
    .unwrap();
    s.apply(
        Action::Break {
            long: false,
            minutes: Some(1),
        },
        1000,
    )
    .unwrap();
    s.expire(61000).unwrap();
    assert!(s.timer.is_none());
    observe(&mut s, 61001, &[], &[]);
    assert!(s.timer.is_none());
    observe(&mut s, 61002, &["a"], &[]);
    observe(&mut s, 63000, &["a"], &[]);
    assert_eq!(s.timer.as_ref().unwrap().started_ms, 61002);
    assert_eq!(s.history.len(), 1);
}

#[test]
fn a_disconnected_pane_is_unknown_until_the_next_confirmed_report() {
    let mut s = State::default();
    s.config.auto_focus = false;
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1100, &["run"], &[("wait", ReportState::Permission)]);
    s.apply(Action::Complete, 2000).unwrap();
    let offline = Agents {
        unavailable_hosts: vec!["lab".into()],
        ..Default::default()
    };
    assert!(s.observe(2000, offline, Source::Snapshot(3000), 3100));
    assert!(s.attention.active[0].unknown && s.attention.pending[0].actor.unknown);
    assert!(s.attention.reviews.is_empty());
    s.expire(302000).unwrap();
    assert_eq!(s.watched_panes().unwrap().len(), 2);
    let recovered = Agents {
        reports: vec![
            (work("run", 300000), ReportState::Done),
            (work("wait", 1100), ReportState::Permission),
        ],
        ..Default::default()
    };
    assert!(s.observe(302000, recovered, Source::Snapshot(302010), 302015));
    assert!(s.attention.reviews[0].during_break);
    assert!(!s.attention.pending[0].actor.unknown);
    assert_eq!(s.attention.pending[0].since_ms, 1100);
    observe(&mut s, 302030, &["wait"], &[]);
    assert!(s.attention.pending.is_empty());
    assert!(s.timer.is_none());
}

#[test]
#[cfg(target_os = "macos")]
fn a_delayed_working_event_starts_the_run_at_confirmation() {
    let mut s = State::default();
    s.config.resume_on_work = true;
    s.apply(
        Action::Break {
            long: false,
            minutes: Some(1),
        },
        1000,
    )
    .unwrap();
    s.expire(61000).unwrap();
    let agent = work("delayed", 61500);
    let sample = Agents {
        working: [agent.clone()].into(),
        observed: true,
        ..Default::default()
    };
    assert!(s.observe(61000, sample, Source::Event(agent), 64000));
    let timer = s.timer.unwrap();
    assert_eq!(timer.started_ms, 64000);
    let runs = timer.agents.parallel.unwrap();
    assert_eq!(runs.runs[0].work.at_ms, timer.started_ms);
}

#[test]
fn partial_snapshot_does_not_authorize_a_restart_or_block_manual_start() {
    let mut s = State::default();
    s.config.resume_on_work = true;
    s.apply(
        Action::Break {
            long: false,
            minutes: Some(1),
        },
        1000,
    )
    .unwrap();
    s.expire(61000).unwrap();
    let sample = Agents {
        unavailable_hosts: vec!["lab".into()],
        ..Default::default()
    };
    assert!(s.observe(61000, sample, Source::Snapshot(61005), 61010));
    assert!(s.attention.awaiting && s.attention.incomplete);
    s.apply(Action::Quick, 62000).unwrap();
    assert!(!s.attention.awaiting);
    assert!(!s.observe(61000, Agents::default(), Source::Snapshot(61050), 62001));
    assert_eq!(s.timer.as_ref().unwrap().started_ms, 62000);
}

#[test]
#[cfg(target_os = "macos")]
fn replayed_events_skip_saves_and_do_not_change_parallel_runs() {
    let mut s = State::default();
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1010, &[], &[]);
    let send = |s: &mut State, at, done, now| {
        let actor = work("agent", at);
        let mut sample = Agents::default();
        if done {
            sample.reports.push((actor.clone(), ReportState::Done));
        } else {
            sample.working.insert(actor.clone());
        }
        s.observe(1000, sample, Source::Event(actor), now)
    };
    assert!(send(&mut s, 1100, false, 1100));
    assert!(send(&mut s, 1200, true, 1200));
    let original = state(&s);
    let mut s: State = serde_json::from_value(original.clone()).unwrap();
    for n in 0..32 {
        assert!(!send(&mut s, 1100, false, 1300 + n));
        assert!(!send(&mut s, 1200, true, 1300 + n));
    }
    assert_eq!(state(&s), original);
    assert!(send(&mut s, 1400, false, 1400));
    assert!(!send(&mut s, 1200, true, 1500));
    assert!(!send(&mut s, 1350, true, 1510));
    let timer = s.timer.as_ref().unwrap();
    assert_eq!(timer.active(1510), Some(1));
    assert_eq!(timer.agents.parallel.as_ref().unwrap().runs.len(), 2);
}

#[test]
fn stale_turn_replays_cannot_reopen_a_review_or_end_new_work() {
    let mut s = State::default();
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1100, &["run"], &[]);
    observe(&mut s, 1200, &[], &[("run", ReportState::Done)]);
    s.apply(Action::Reviewed { id: 1 }, 1300).unwrap();
    let delayed = Agents {
        working: [work("run", 1100)].into(),
        ..Default::default()
    };
    assert!(s.observe(1000, delayed, Source::Snapshot(1150), 1350));
    observe(&mut s, 1400, &[], &[("run", ReportState::Done)]);
    observe(&mut s, 1500, &["run"], &[]);
    let old = Agents {
        reports: vec![(work("run", 1200), ReportState::Done)],
        ..Default::default()
    };
    assert!(s.observe(1000, old, Source::Snapshot(1600), 1601));
    assert!(s.attention.reviews.is_empty());
    observe(&mut s, 1700, &[], &[("run", ReportState::Done)]);
    assert_eq!(s.attention.reviews.len(), 1);
}

#[test]
fn waiting_across_a_break_is_counted_only_in_running_focus_time() {
    let mut s = State::default();
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1100, &["a"], &[]);
    observe(&mut s, 1500, &[], &[("a", ReportState::Blocked)]);
    s.apply(Action::Complete, 2000).unwrap();
    s.expire(302000).unwrap();
    observe(&mut s, 302000, &[], &[("a", ReportState::Blocked)]);
    observe(&mut s, 303000, &["a"], &[]);
    s.apply(Action::Stop { note: None }, 303500).unwrap();
    assert_eq!(
        s.today(303500).unwrap().workload.by_active[&0].waiting_ms,
        1500
    );
}

#[test]
fn review_switch_records_each_interval_once_and_rejects_a_stale_click() {
    let mut s = State::default();
    s.apply(Action::Quick, 1000).unwrap();
    observe(&mut s, 1100, &["a", "b", "c"], &[]);
    observe(
        &mut s,
        1200,
        &[],
        &[
            ("a", ReportState::Done),
            ("b", ReportState::Done),
            ("c", ReportState::Done),
        ],
    );
    let action = || serde_json::from_value(json!({"op":"switchreview","started_ms":1000})).unwrap();
    s.apply(action(), 5000).unwrap();
    assert!(s.apply(action(), 5500).is_err());
    for id in 1..=3 {
        s.apply(Action::Reviewed { id }, 6000).unwrap();
    }
    s.apply(Action::Stop { note: None }, 605000).unwrap();
    let day = s.today(605000).unwrap().totals;
    assert_eq!(
        (day.focus_ms, day.review_ms, day.completed),
        (4000, 600000, 0)
    );
    assert!(s.attention.reviews.is_empty());
}

#[test]
fn verification_links_are_explicit_and_open_only_as_https() {
    for bad in [
        "http://host/run",
        "https://user@host/run",
        "file:///tmp/report",
        "https://host/ a",
        "https://host/\\x",
        "https://./",
        "https://foo..bar/",
    ] {
        assert!(!valid_link(bad), "{bad}");
    }
    assert!(valid_link("https://example.org/run/8?job=build#step"));
}
