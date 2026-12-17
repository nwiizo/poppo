use super::{Agents, Lang, Source, Working};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OriginKind {
    #[default]
    Manual,
    AfterBreak,
    AutoBreak,
    Launch,
    Working,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Origin {
    pub kind: OriginKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub session_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub block_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pane: String,
}

impl Origin {
    pub fn label(&self, agents: &Agents, lang: Lang) -> String {
        let reason = match self.kind {
            OriginKind::Manual => lang.pick("手動開始", "Manual start"),
            OriginKind::AfterBreak => lang.pick("休憩明け", "After break"),
            OriginKind::AutoBreak => lang.pick("完走後の休憩", "After completion"),
            OriginKind::Launch => lang.pick("Rex で起動", "Rex launch"),
            OriginKind::Working => lang.pick("Working を検出", "Working detected"),
        };
        if self.block_id.is_empty() {
            return reason.to_owned();
        }
        let name = agents
            .sessions
            .get(&self.session_id)
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.session_id);
        let short = self
            .block_id
            .get(self.block_id.len().saturating_sub(6)..)
            .unwrap_or(&self.block_id);
        let mut parts = vec![reason, name];
        if !self.pane.is_empty() && self.pane != "shell" && self.pane != name {
            parts.push(&self.pane);
        }
        parts.push(short);
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportState {
    Done,
    Blocked,
    Permission,
    Error,
    Unknown,
}

impl ReportState {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Permission => lang.pick("承認待ち", "Approval needed"),
            Self::Blocked => lang.pick("入力待ち", "Input needed"),
            Self::Error => lang.pick("エラー", "Error"),
            Self::Done => lang.pick("完了", "Done"),
            Self::Unknown => lang.pick("未確認", "Unconfirmed"),
        }
    }
    fn waiting(self) -> bool {
        matches!(self, Self::Permission | Self::Blocked)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Interval {
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
}

#[derive(Serialize, Deserialize)]
pub struct Gap {
    pub host: String,
    #[serde(flatten)]
    pub interval: Interval,
}

#[derive(Serialize, Deserialize)]
pub struct Wait {
    pub work: Working,
    pub kind: ReportState,
    pub ended_ms: Option<i64>,
    pub resolved: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Change {
    pub work: Working,
    pub state: ReportState,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    pub origin: Option<Origin>,
    pub pauses: Vec<Interval>,
    pub waits: Vec<Wait>,
    pub gaps: Vec<Gap>,
    pub changes: Vec<Change>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Working>,
}

impl Working {
    fn identity(&self) -> (&str, &str, &str, &str) {
        (&self.session_id, &self.block_id, &self.record_id, &self.app)
    }
}

impl Agents {
    pub fn count_label(&self, lang: Lang) -> Option<String> {
        let (agents, runs) = self.counts();
        if agents == 0 {
            return None;
        }
        let mut text = format!("{} {agents}", lang.pick("エージェント", "Agents"));
        if let Some(runs) = runs {
            text.push_str(&format!(" · {} {runs}", lang.pick("稼働区間", "Runs")));
        }
        Some(text)
    }
    pub fn counts(&self) -> (usize, Option<usize>) {
        let unique: BTreeSet<_> = self.working.iter().map(Working::identity).collect();
        (unique.len(), self.parallel.as_ref().map(|p| p.runs.len()))
    }
    pub fn unmeasured(&self) -> impl Iterator<Item = &Working> {
        let measured: BTreeSet<_> = self
            .parallel
            .iter()
            .flat_map(|p| p.runs.iter().map(|run| run.work.identity()))
            .collect();
        self.working
            .iter()
            .filter(move |work| !measured.contains(&work.identity()))
    }
    fn signal(&self, work: &Working) -> Option<(&Working, ReportState)> {
        self.reports
            .iter()
            .find(|(w, _)| w.same_agent(work))
            .map(|(w, s)| (w, *s))
    }
    fn contains_agent(&self, work: &Working) -> bool {
        self.working.iter().any(|w| w.same_agent(work))
    }
}

impl Timeline {
    pub(super) fn started(kind: OriginKind) -> Self {
        Self {
            origin: Some(Origin {
                kind,
                ..Origin::default()
            }),
            ..Self::default()
        }
    }
    pub(super) fn pause(&mut self, agents: &Agents, now: i64) {
        self.change_scope(now);
        self.pauses.push(Interval {
            started_ms: now,
            ended_ms: None,
        });
        if let Some(p) = agents.parallel.as_ref().filter(|p| !p.stale(now)) {
            self.pending.extend(
                p.runs
                    .iter()
                    .filter(|r| r.ended_ms.is_none())
                    .map(|r| r.work.clone()),
            );
        }
    }
    pub(super) fn resume(&mut self, now: i64) {
        if let Some(last) = self.pauses.last_mut().filter(|p| p.ended_ms.is_none()) {
            last.ended_ms = Some(now.max(last.started_ms));
        }
    }
    fn stop_observing(&mut self, now: i64) {
        for gap in &mut self.gaps {
            gap.interval.ended_ms.get_or_insert(now);
        }
        for wait in &mut self.waits {
            wait.ended_ms.get_or_insert(now);
        }
        self.pending.clear();
    }
    pub(super) fn change_scope(&mut self, now: i64) {
        self.stop_observing(now);
        self.changes.clear();
    }
    pub(super) fn finish(&mut self, now: i64) {
        self.resume(now);
        self.stop_observing(now);
    }
    pub fn coverage(&self, agents: &Agents, lang: Lang) -> &'static str {
        if !agents.observed {
            lang.pick("未観測", "Not observed")
        } else if agents.missed || !agents.unavailable_hosts.is_empty() || !self.gaps.is_empty() {
            lang.pick("一部未確認", "Partly observed")
        } else {
            lang.pick("稼働なし", "No activity")
        }
    }

    // Compare only agents that were active at the pause boundary. A missing
    // record cannot tell us whether the job finished or its pane disappeared.
    fn compare_resume(&mut self, sample: &Agents) {
        if self.pending.is_empty() || sample.local_only {
            return;
        }
        for work in self.pending.drain(..) {
            if !sample.contains_agent(&work) {
                let state = sample
                    .signal(&work)
                    .map_or(ReportState::Unknown, |(_, state)| state);
                self.changes.push(Change { work, state });
            }
        }
    }
    // A snapshot can carry an old Rex timestamp. Apply the same boundary
    // before calculating active runs, ongoing work, and waiting intervals.
    pub(super) fn bound_recovery(&self, sample: &mut Agents, now: i64) {
        let recovering: BTreeSet<_> = self
            .gaps
            .iter()
            .filter(|g| g.interval.ended_ms.is_none())
            .map(|g| g.host.as_str())
            .filter(|host| {
                if host.is_empty() {
                    !sample.missed
                } else {
                    !sample.local_only && !sample.unavailable_hosts.iter().any(|h| h == host)
                }
            })
            .collect();
        if recovering.is_empty() {
            return;
        }
        let bound = |w: &mut Working| {
            let host = w.session_id.split_once('@').map_or("", |(_, host)| host);
            if recovering.contains(host) {
                w.at_ms = now;
            }
        };
        sample.working = std::mem::take(&mut sample.working)
            .into_iter()
            .map(|mut w| {
                bound(&mut w);
                w
            })
            .collect();
        for (work, _) in &mut sample.reports {
            bound(work);
        }
    }

    fn reconcile_hosts(&mut self, sample: &Agents, now: i64) {
        let mut missing: BTreeSet<&str> = sample
            .unavailable_hosts
            .iter()
            .map(String::as_str)
            .collect();
        // The empty host denotes this Mac. A host literally named "local" is remote.
        if sample.missed {
            missing.insert("");
        }
        for gap in self
            .gaps
            .iter_mut()
            .filter(|g| g.interval.ended_ms.is_none())
        {
            if sample.local_only && !gap.host.is_empty() {
                continue;
            }
            if !missing.remove(gap.host.as_str()) {
                gap.interval.ended_ms = Some(now);
            }
        }
        for host in missing {
            if sample.local_only && !host.is_empty() {
                continue;
            }
            self.gaps.push(Gap {
                host: host.to_owned(),
                interval: Interval {
                    started_ms: now,
                    ended_ms: None,
                },
            });
        }
    }
    pub(super) fn observe(&mut self, known: &Agents, sample: &Agents, source: &Source, now: i64) {
        if let Some(origin) = &mut self.origin
            && origin.pane.is_empty()
            && let Some(name) = sample.panes.get(&origin.block_id)
        {
            origin.pane = name.clone();
        }
        let target = match source {
            Source::Snapshot(_) => {
                self.compare_resume(sample);
                self.reconcile_hosts(sample, now);
                None
            }
            #[cfg(target_os = "macos")]
            Source::Event(work) => Some(work),
        };
        for wait in self.waits.iter_mut().filter(|w| w.ended_ms.is_none()) {
            if target.is_some_and(|w: &Working| !w.same_record(&wait.work))
                || sample.local_only && wait.work.session_id.contains('@')
            {
                continue;
            }
            let signal = sample.signal(&wait.work);
            if signal.is_some_and(|(_, s)| s == wait.kind) {
                continue;
            }
            let active = sample.working.iter().find(|w| w.same_agent(&wait.work));
            let at = signal
                .map(|(w, _)| w)
                .or(active)
                .or(target)
                .map_or(now, |w| w.at_ms);
            wait.ended_ms = Some(at.clamp(wait.work.at_ms, now.max(wait.work.at_ms)));
            wait.resolved =
                active.is_some() || signal.is_some_and(|(_, s)| s != ReportState::Unknown);
        }
        for (work, kind) in &sample.reports {
            if !kind.waiting()
                || !known.contains_agent(work)
                || self
                    .waits
                    .iter()
                    .any(|w| w.ended_ms.is_none() && w.work.same_agent(work))
            {
                continue;
            }
            let mut work = work.clone();
            // A refreshed status may refer to an earlier running segment.
            let previous = known.parallel.as_ref().map_or(0, |p| p.as_of_ms);
            work.at_ms = work.at_ms.max(previous).min(now);
            self.waits.push(Wait {
                work,
                kind: *kind,
                ended_ms: None,
                resolved: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Action, Mode, State};

    fn work(id: &str, at_ms: i64) -> Working {
        Working {
            at_ms,
            session_id: "session:a@dev".into(),
            block_id: "block:b".into(),
            record_id: id.into(),
            app: "Codex".into(),
            title: String::new(),
        }
    }
    fn scan(
        s: &mut State,
        at: i64,
        active: &[&str],
        reports: &[(&str, ReportState)],
        down: &[&str],
    ) {
        let sample = Agents {
            observed: true,
            working: active.iter().map(|id| work(id, at)).collect(),
            reports: reports
                .iter()
                .map(|(id, state)| (work(id, at), *state))
                .collect(),
            unavailable_hosts: down.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let since = s.observing_since(at).unwrap();
        assert!(s.observe(since, sample, Source::Snapshot(at), at));
    }
    #[test]
    fn resume_only_compares_the_previous_active_children_once() {
        let mut s = State::default();
        s.apply(Action::Quick, 1000).unwrap();
        scan(&mut s, 1000, &["a", "b", "c", "d", "left"], &[], &[]);
        scan(&mut s, 2000, &["a", "b", "c", "d"], &[], &[]);
        s.apply(Action::Pause, 3000).unwrap();
        let mut s: State = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        s.apply(Action::Resume, 9000).unwrap();
        scan(
            &mut s,
            9200,
            &["a"],
            &[
                ("b", ReportState::Done),
                ("c", ReportState::Permission),
                ("other", ReportState::Done),
            ],
            &[],
        );
        scan(&mut s, 9300, &["a"], &[("c", ReportState::Permission)], &[]);
        scan(&mut s, 9500, &["a", "c"], &[], &[]);
        let t = s.timer.as_ref().unwrap();
        assert_eq!(
            t.timeline
                .changes
                .iter()
                .map(|c| (&*c.work.record_id, c.state))
                .collect::<Vec<_>>(),
            [
                ("b", ReportState::Done),
                ("c", ReportState::Permission),
                ("d", ReportState::Unknown)
            ]
        );
        assert_eq!(t.timeline.waits.len(), 1);
        let wait = &t.timeline.waits[0];
        assert!(wait.resolved);
        assert_eq!((wait.work.at_ms, wait.ended_ms), (9200, Some(9500)));
        assert_eq!(t.agents.counts(), (5, Some(7)));
        s.apply(Action::Pause, 9600).unwrap();
        s.apply(Action::Resume, 9700).unwrap();
        scan(&mut s, 9800, &["a", "c"], &[], &[]);
        assert!(s.timer.as_ref().unwrap().timeline.changes.is_empty());
    }

    #[test]
    fn late_scan_preserves_brief_work_without_reopening_finished_runs() {
        let mut s = State::default();
        s.apply(Action::Quick, 1000).unwrap();
        scan(&mut s, 1100, &["a"], &[], &[]);
        scan(&mut s, 2000, &[], &[("a", ReportState::Permission)], &[]);
        let late = Agents {
            observed: true,
            working: [work("a", 1200), work("brief", 1300)].into(),
            unavailable_hosts: vec!["old-host".into()],
            ..Agents::default()
        };
        assert!(s.observe(1000, late, Source::Snapshot(1200), 2400));
        let t = s.timer.as_ref().unwrap();
        assert_eq!(t.active(2400), Some(0));
        assert!(t.timeline.gaps.is_empty() && t.agents.unavailable_hosts.is_empty());
        assert_eq!(t.timeline.waits[0].ended_ms, None);
        assert_eq!(t.agents.counts(), (2, Some(1)));
        let output = crate::markdown::render(&s, 2400, crate::markdown::Scope::Current).unwrap();
        assert!(output.contains("Codex / brief"), "{output}");
    }

    #[test]
    fn recovering_a_host_does_not_backdate_activity_into_the_gap() {
        let mut s = State::default();
        s.apply(Action::Quick, 1000).unwrap();
        scan(&mut s, 1200, &[], &[], &["dev"]);
        let sample = Agents {
            observed: true,
            working: [work("a", 1000)].into_iter().collect(),
            ..Default::default()
        };
        assert!(s.observe(1000, sample, Source::Snapshot(4000), 4500));
        let timer = s.timer.as_ref().unwrap();
        assert_eq!(timer.timeline.gaps[0].interval.ended_ms, Some(4500));
        assert_eq!(
            timer.agents.parallel.as_ref().unwrap().runs[0].work.at_ms,
            4500
        );
        assert_eq!(timer.agents.working.first().unwrap().at_ms, 4500);
    }

    #[test]
    fn host_gaps_survive_recovery_and_do_not_include_pause_time() {
        let mut s = State::default();
        s.config.stop_if_idle = true;
        s.config.focus_minutes = 1;
        s.apply(Action::Quick, 1000).unwrap();
        scan(&mut s, 1200, &[], &[], &["dev", "other"]);
        scan(&mut s, 1500, &[], &[], &["dev"]);
        let mut cached = Agents::default();
        s.include_remote(&mut cached, 1700);
        assert!(s.observe(1000, cached, Source::Snapshot(1700), 1700));
        s.apply(Action::Pause, 2000).unwrap();
        s.apply(Action::Resume, 5000).unwrap();
        scan(&mut s, 5100, &[], &[], &["dev"]);
        scan(&mut s, 5400, &[], &[], &[]);
        s.expire(64000).unwrap();
        let e = &s.history[0];
        assert_eq!(e.mode, Mode::Focus);
        assert!(e.stopped_idle && e.agents.unavailable_hosts.is_empty());
        assert_eq!(e.timeline.coverage(&e.agents, Lang::Ja), "一部未確認");
        assert_eq!(
            e.timeline
                .gaps
                .iter()
                .map(|g| (g.host.as_str(), g.interval.started_ms, g.interval.ended_ms))
                .collect::<Vec<_>>(),
            [
                ("dev", 1200, Some(2000)),
                ("other", 1200, Some(1500)),
                ("dev", 5100, Some(5400))
            ]
        );
    }

    #[test]
    fn break_chain_and_manual_start_have_distinct_origins() {
        let mut s = State::default();
        s.apply(Action::Quick, 1000).unwrap();
        s.apply(Action::Complete, 2000).unwrap();
        s.expire(302000).unwrap();
        assert!(matches!(
            s.history[0].timeline.origin.as_ref().unwrap().kind,
            OriginKind::Manual
        ));
        assert!(matches!(
            s.history[1].timeline.origin.as_ref().unwrap().kind,
            OriginKind::AutoBreak
        ));
        assert!(matches!(
            s.timer.unwrap().timeline.origin.unwrap().kind,
            OriginKind::AfterBreak
        ));
    }
}
