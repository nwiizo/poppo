use super::*;
use crate::timer::{Mode, Origin, OriginKind};

fn launch(dir: &Path, reported: i64) -> Option<i64> {
    let origin = Origin {
        kind: OriginKind::Working,
        session_id: "session:a".into(),
        block_id: "block:a".into(),
        ..Origin::default()
    };
    agent_launched_in(dir, origin, Some(reported)).unwrap()
}

#[test]
fn changing_a_single_preference_keeps_the_saved_cycle_and_rex_policy() {
    let dir = tempfile::tempdir().unwrap();
    let settings = Action::Settings {
        focus: Some(17),
        short: Some(3),
        long: Some(12),
        every: Some(4),
        auto_focus: Some(false),
        auto_start: Some(true),
        stop_if_idle: Some(true),
        resume_on_work: None,
        parallel_limit: None,
        long_run_minutes: None,
    };
    update_in(dir.path(), Some(settings)).unwrap();
    let edit = serde_json::from_str(r#"{"op":"settings","short":4}"#).unwrap();
    update_in(dir.path(), Some(edit)).unwrap();
    let config = update_in(dir.path(), None).unwrap().state.config;
    assert_eq!(
        (
            config.focus_minutes,
            config.short_break_minutes,
            config.long_break_minutes,
            config.long_break_every
        ),
        (17, 4, 12, 4)
    );
    assert!(!config.auto_focus && config.auto_start && config.stop_if_idle);
}

#[test]
fn working_after_a_break_deadline_does_not_depend_on_menu_poll_order() {
    // Given a one-minute break ending at 61000, with no menu poll yet,
    // When the next report arrives, settle the expired break exactly once.
    for (auto_focus, reported, agent_started) in [
        (false, 60_999, false),
        (false, 61_000, false),
        (false, 61_001, true),
        (true, 61_001, false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("state.json");
        let mut state = State::default();
        state.config.auto_start = true;
        state.config.auto_focus = auto_focus;
        state
            .apply(
                Action::Break {
                    long: false,
                    minutes: Some(1),
                },
                1000,
            )
            .unwrap();
        fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
        let start = launch(dir.path(), reported);
        let saved = load_file(&path).unwrap().unwrap();
        assert_eq!(
            saved.history.len(),
            1,
            "expiry must be persisted even without a launch"
        );
        assert_eq!(saved.history[0].ended_ms, 61_000);
        assert_eq!(start.is_some(), agent_started);
        let current = saved.timer.as_ref();
        assert_eq!(current.is_some(), auto_focus || agent_started);
        if let Some(t) = current {
            assert_eq!(t.mode, Mode::Focus);
            let expected = if auto_focus {
                OriginKind::AfterBreak
            } else {
                OriginKind::Working
            };
            assert!(t.timeline.origin.as_ref().unwrap().kind == expected);
        }
        let polled = update_in(dir.path(), None).unwrap();
        assert_eq!(polled.state.history.len(), 1);
        assert_eq!(
            polled.state.timer.map(|t| t.started_ms),
            current.map(|t| t.started_ms)
        );
    }
}

#[test]
fn fresh_work_after_an_idle_focus_deadline_can_start_a_new_round() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    let mut state = State::default();
    state.config.auto_start = true;
    state.config.focus_minutes = 1;
    state.config.stop_if_idle = true;
    state.apply(Action::Quick, 1000).unwrap();
    fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    let started = launch(dir.path(), 61_001).expect("new work after an idle round");
    let saved = load_file(&path).unwrap().unwrap();
    assert_eq!(saved.history.len(), 1);
    assert!(saved.history[0].stopped_idle);
    assert_eq!(saved.timer.unwrap().started_ms, started);
}
