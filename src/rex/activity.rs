use super::{Record, Session, Status, read_batch, remote, scan_blocks, status};
use crate::timer::{Agents, ReportState, Working};
use jiff::Timestamp;
use std::collections::BTreeSet;

pub(super) fn text(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect()
}

pub(super) fn agent_name(app: &str) -> Option<&'static str> {
    match app.to_ascii_lowercase().as_str() {
        "codex" | "codex-cli" => Some("Codex"),
        "claude" | "claude-code" | "claude code" => Some("Claude Code"),
        "gemini" | "gemini-cli" | "gemini cli" => Some("Gemini CLI"),
        "opencode" => Some("OpenCode"),
        "copilot" | "copilot-cli" => Some("Copilot"),
        "cursor" | "cursor-agent" => Some("Cursor"),
        "pi" => Some("Pi"),
        _ => None,
    }
}

impl Record {
    pub(super) fn report_state(&self) -> ReportState {
        match self.state.as_str() {
            "blocked" if self.kind.as_deref() == Some("permission") => ReportState::Permission,
            "blocked" => ReportState::Blocked,
            "done" => ReportState::Done,
            "error" => ReportState::Error,
            _ => ReportState::Unknown,
        }
    }
    pub(super) fn name(&self) -> String {
        let app = self
            .effective_app
            .as_deref()
            .or(self.app.as_deref())
            .unwrap_or_default();
        if app.is_empty() {
            return "Terminal".into();
        }
        agent_name(app).map_or_else(|| text(app), str::to_owned)
    }

    pub(super) fn reported_ms(&self) -> Option<i64> {
        self.updated_at
            .as_deref()
            .and_then(|s| s.parse::<Timestamp>().ok())
            .map(|ts| ts.as_millisecond())
    }

    // A snapshot includes work that predates the timer. Event replays from
    // before this running segment must not be counted as fresh starts.
    pub(super) fn observation(
        &self,
        session: &str,
        block: &str,
        since: i64,
        snapshot: bool,
    ) -> Option<Working> {
        let reported = self.reported_ms();
        if !snapshot && reported.is_some_and(|ms| ms < since) {
            return None;
        }
        let now = Timestamp::now().as_millisecond();
        let at_ms = reported
            .unwrap_or(if snapshot { since } else { now })
            .min(now)
            .max(since);
        Some(Working {
            at_ms,
            session_id: session.into(),
            block_id: block.into(),
            record_id: text(&self.id),
            app: self.name(),
            title: self.title.as_deref().map(text).unwrap_or_default(),
        })
    }
}

fn collect(
    result: &mut Agents,
    session: &Session,
    block: &str,
    pane: &str,
    snapshot: Status,
    since: i64,
) {
    result.observed = true;
    for record in snapshot.records {
        if let Some(mut w) = record.observation(&session.session_id, block, since, true) {
            if record.state != "working" {
                // Preserve the actual order of requests and completions across a break.
                // The timer clamps these to its own segment after processing the handoff.
                if let Some(reported) = record.reported_ms() {
                    w.at_ms = w.at_ms.min(reported);
                }
                if matches!(record.state.as_str(), "blocked" | "error") {
                    result.panes.insert(block.to_owned(), text(pane));
                    result
                        .sessions
                        .insert(session.session_id.clone(), text(&session.label));
                }
                result.reports.push((w, record.report_state()));
                continue;
            }
            result.working.insert(w);
            let name = text(pane);
            if !name.is_empty() {
                result.panes.insert(block.to_owned(), name);
            }
            let label = text(&session.label);
            if !label.is_empty() {
                result.sessions.insert(session.session_id.clone(), label);
            }
        }
    }
}

pub fn observe(
    scope: &str,
    since: i64,
    watched: Option<BTreeSet<(String, String)>>,
    hosts: &BTreeSet<String>,
    deferred: &BTreeSet<String>,
    origin: Option<&crate::timer::Origin>,
) -> Agents {
    let mut result = Agents {
        unavailable_hosts: deferred.iter().cloned().collect(),
        ..Agents::default()
    };
    let deferred_session = |id: &str| {
        id.split_once('@')
            .is_some_and(|(_, host)| deferred.contains(host))
    };
    if let Some(panes) = watched {
        for (session_id, block_id) in panes {
            if deferred_session(&session_id) {
                continue;
            }
            if (scope != "all" && scope != session_id)
                || !super::valid_session(&session_id)
                || !super::valid_id(&block_id, "block:")
            {
                result.missed = true;
                continue;
            }
            let session = Session {
                session_id,
                label: String::new(),
            };
            match status(&session.session_id, &block_id) {
                Ok(snapshot) => collect(&mut result, &session, &block_id, "", snapshot, since),
                Err(_) => result.missed = true,
            }
        }
        return result;
    }
    if deferred_session(scope) {
        return result;
    }
    let Ok(mut list) = remote::discover(scope, hosts) else {
        if let Some((_, host)) = scope.split_once('@') {
            result.unavailable_hosts.push(host.to_owned());
        } else {
            result.missed = true;
            result.unavailable_hosts.extend(hosts.iter().cloned());
        }
        return result;
    };
    list.unavailable_hosts.extend(result.unavailable_hosts);
    observe_sessions(list, scope, since, origin)
}

pub(super) fn observe_sessions(
    list: super::Sessions,
    scope: &str,
    since: i64,
    origin: Option<&crate::timer::Origin>,
) -> Agents {
    let mut result = Agents {
        unavailable_hosts: list.unavailable_hosts,
        ..Agents::default()
    };
    let mut targets = Vec::new();
    let panes = read_batch(&list.sessions, scan_blocks);
    for (session, panes) in list.sessions.iter().zip(panes) {
        let Ok(panes) = panes else {
            result.unavailable(session);
            continue;
        };
        if panes.is_empty() {
            result.observed = true;
        }
        // A launch can start the timer while the agent still awaits its first prompt.
        if let Some(origin) = origin.filter(|o| o.session_id == session.session_id)
            && let Some(pane) = panes.iter().find(|p| p.block_id == origin.block_id)
        {
            result
                .panes
                .insert(pane.block_id.clone(), text(&pane.label));
            result
                .sessions
                .insert(session.session_id.clone(), text(&session.label));
        }
        for pane in panes {
            if let Some(snapshot) = pane.poppo_status {
                collect(
                    &mut result,
                    session,
                    &pane.block_id,
                    &pane.label,
                    snapshot,
                    since,
                );
            } else {
                targets.push((session, pane));
            }
        }
    }
    let reports = read_batch(&targets, |(s, pane)| status(&s.session_id, &pane.block_id));
    for ((session, pane), report) in targets.into_iter().zip(reports) {
        match report {
            Ok(snapshot) => collect(
                &mut result,
                session,
                &pane.block_id,
                &pane.label,
                snapshot,
                since,
            ),
            Err(_) => result.unavailable(session),
        }
    }
    if list.sessions.is_empty() {
        result.observed = scope == "all";
        if let Some((_, host)) = scope.split_once('@') {
            result.unavailable_hosts.push(host.to_owned());
        } else {
            result.missed = !result.observed;
        }
    }
    result
}

impl Agents {
    fn unavailable(&mut self, session: &Session) {
        if let Some((_, host)) = session.session_id.split_once('@') {
            if !self.unavailable_hosts.iter().any(|s| s == host) {
                self.unavailable_hosts.push(host.to_owned());
            }
        } else {
            self.missed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Action, Source, State};

    #[test]
    fn repeated_updates_are_one_run_and_pause_splits_parallel_time() {
        let mut state = State::default();
        state
            .apply(
                Action::Start {
                    flow: true,
                    minutes: None,
                    task: None,
                },
                1000,
            )
            .unwrap();
        let snapshot = |time, records: &[(&str, &str)]| Agents {
            observed: true,
            working: records
                .iter()
                .map(|(block, child)| Working {
                    at_ms: time,
                    session_id: "session:a".into(),
                    block_id: (*block).into(),
                    record_id: (*child).into(),
                    app: "Codex".into(),
                    title: String::new(),
                })
                .collect(),
            ..Agents::default()
        };
        let timer = state.timer.as_mut().unwrap();
        let one = [("block:a", "")];
        let many = [("block:a", ""), ("block:b", ""), ("block:b", "child")];
        timer.merge(snapshot(1000, &one), Source::Snapshot(1000), 1000);
        timer.merge(snapshot(2000, &many), Source::Snapshot(2000), 2000);
        timer.merge(snapshot(4000, &many), Source::Snapshot(4000), 4000);
        let p = timer.agents.parallel.as_ref().unwrap();
        assert_eq!((p.active(), p.peak, p.runs.len()), (3, 3, 3));
        assert_eq!(p.runs[0].work.at_ms, 1000);
        timer.merge(snapshot(5000, &one), Source::Snapshot(5000), 5000);
        let p = timer.agents.parallel.as_ref().unwrap();
        assert_eq!((p.active(), p.overlap_ms), (1, 3000));
        state.apply(Action::Pause, 6000).unwrap();
        assert_eq!(state.timer.as_ref().unwrap().active(6000), None);
        state.apply(Action::Resume, 30000).unwrap();
        state
            .timer
            .as_mut()
            .unwrap()
            .merge(snapshot(30000, &many), Source::Snapshot(30000), 30000);
        state.apply(Action::Complete, 32000).unwrap();
        let p = state.history[0].agents.parallel.as_ref().unwrap();
        assert_eq!(
            state.timer.as_ref().unwrap().mode,
            crate::timer::Mode::Break
        );
        assert_eq!((p.active(), p.peak, p.overlap_ms), (0, 3, 5000));
        assert_eq!(p.runs[0].ended_ms, Some(6000));
        assert_eq!(p.runs.len(), 6);
    }

    #[test]
    fn changing_tracking_scope_invalidates_the_count_until_the_next_scan() {
        let mut state = State::default();
        state.apply(Action::Quick, 1000).unwrap();
        let empty = Agents {
            observed: true,
            ..Agents::default()
        };
        state
            .timer
            .as_mut()
            .unwrap()
            .merge(empty.clone(), Source::Snapshot(1100), 1200);
        assert_eq!(state.timer.as_ref().unwrap().active(1250), Some(0));
        state
            .apply(
                Action::Track {
                    scope: "off".into(),
                },
                1300,
            )
            .unwrap();
        assert_eq!(state.timer.as_ref().unwrap().active(1350), None);
        state
            .apply(
                Action::Track {
                    scope: "all".into(),
                },
                1400,
            )
            .unwrap();
        assert_eq!(state.timer.as_ref().unwrap().active(1450), None);
        let timer = state.timer.as_mut().unwrap();
        timer.merge(empty, Source::Snapshot(1500), 1600);
        assert_eq!(timer.active(1700), Some(0));
        assert_eq!(timer.active(20000), None);
    }

    #[test]
    fn pane_title_name_and_program_title_survive_finish_and_reload() {
        let mut state = State::default();
        state.apply(Action::Quick, 1000).unwrap();
        let mut sample: Agents =
            serde_json::from_str(r#"{"titles":{"block:a":"Poppo UI"}}"#).unwrap();
        collect(&mut sample,&Session{session_id:"session:x".into(),label:"開発".into()},
            "block:a","実装",serde_json::from_str(r#"{"records":[{"app":"codex","state":"working","title":"通知の修正","msg":"private"}]}"#).unwrap(),1000);
        state.observe(1000, sample, Source::Snapshot(1000), 1100);
        let task = &state.timer.as_ref().unwrap().task;
        assert!(task.contains("Poppo UI") && task.contains("開発"), "{task}");
        let rename = |block: &str, name: &str| Action::Label {
            started_ms: 1000,
            block: block.into(),
            name: name.into(),
        };
        assert!(state.apply(rename("block:other", "別件"), 1200).is_err());
        state.apply(rename("block:a", "UI の改善"), 1300).unwrap();
        assert!(state.timer.as_ref().unwrap().task.contains("UI の改善"));
        state.apply(Action::Stop { note: None }, 2000).unwrap();
        state.apply(rename("block:a", "表示の改善"), 2100).unwrap();
        let history = serde_json::to_string(&state).unwrap();
        assert!(!history.contains("private"));
        let restored: State = serde_json::from_str(&history).unwrap();
        let report = restored.history[0].agents.summary(crate::timer::Lang::Ja);
        let markdown =
            crate::markdown::render(&restored, 3000, crate::markdown::Scope::Session(1000))
                .unwrap();
        assert!(
            markdown.contains("最大並列 1") && markdown.contains("00:01"),
            "{markdown}"
        );
        assert!(!markdown.contains("private"));
        assert!(restored.history[0].task.contains("表示の改善"));
        for label in [
            "Codex",
            "実装",
            "開発",
            "Poppo UI",
            "通知の修正",
            "表示の改善",
        ] {
            assert!(report.contains(label), "{report}");
            assert!(markdown.contains(label), "{markdown}");
        }
    }

    #[test]
    fn starting_snapshot_includes_older_work_and_every_pane_and_child() {
        let session = Session {
            session_id: "session:a".into(),
            label: "Poppo".into(),
        };
        let mut sample = Agents::default();
        let snapshot = r#"{"records":[{"state":"working","updated_at":"2020-01-01T00:00:00Z","app":"codex"},{"id":"child","state":"working","effective_app":"codex"},{"state":"working","app":"lint"},{"state":"done","app":"stale"},{"state":"blocked"},{"state":"idle"}]}"#;
        let since = 1_700_000_000_000;
        for block in ["block:a", "block:b", "block:b"] {
            collect(
                &mut sample,
                &session,
                block,
                if block == "block:a" {
                    "実装"
                } else {
                    "検証"
                },
                serde_json::from_str(snapshot).unwrap(),
                since,
            );
        }
        assert_eq!(sample.working.len(), 6);
        assert!(sample.working.iter().all(|w| w.at_ms == since));
        for flow in [false, true] {
            let mut state = State::default();
            state
                .apply(
                    Action::Start {
                        task: None,
                        minutes: None,
                        flow,
                    },
                    since,
                )
                .unwrap();
            let timer = state.timer.as_mut().unwrap();
            assert!(timer.merge(sample.clone(), Source::Snapshot(since), since));
            assert!(!timer.merge(sample.clone(), Source::Snapshot(since), since));
            for name in ["Codex", "Poppo", "lint", "実装", "検証"] {
                assert!(timer.task.contains(name), "{}", timer.task);
            }
            state.apply(Action::Pause, since + 1000).unwrap();
            assert_eq!(
                state.timer.as_ref().unwrap().tracking_since(since + 2000),
                None
            );
            state
                .apply(Action::Stop { note: None }, since + 3000)
                .unwrap();
            assert_eq!(state.history[0].agents.working.len(), 6);
            assert_eq!(state.history[0].agents.panes["block:b"], "検証");
            assert_eq!(state.history[0].agents.panes["block:a"], "実装");
        }
    }
}
