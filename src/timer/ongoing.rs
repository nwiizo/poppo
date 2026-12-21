use super::{Agents, Mode, Source, State, Working};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(super) const MAX_GAP_MS: i64 = 15_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub since_ms: i64,
    pub rounds: usize,
}

#[derive(Serialize, Deserialize)]
struct Current {
    #[serde(flatten)]
    work: Working,
    rounds: usize,
    last_focus_ms: Option<i64>,
}

// Only the currently running identities cross a break. Focus and overlap
// durations continue to come exclusively from each timer's own runs.
#[derive(Default, Serialize, Deserialize)]
pub struct Ongoing {
    items: Vec<Current>,
    as_of_ms: i64,
    missed: bool,
}

impl Ongoing {
    fn stale(&self, now: i64) -> bool {
        now.saturating_sub(self.as_of_ms) > MAX_GAP_MS
    }

    fn update(
        &mut self,
        sample: &Agents,
        source: &Source,
        now: i64,
        focus: Option<i64>,
        idle: bool,
    ) {
        let target: Option<&Working> = match source {
            Source::Snapshot(start) if *start < self.as_of_ms => return,
            Source::Snapshot(_) => None,
            #[cfg(target_os = "macos")]
            Source::Event(w) => Some(w),
        };
        if self.as_of_ms != 0 && self.stale(now) {
            self.items.clear();
            self.missed = true;
        }
        self.items.retain(|row| {
            target.is_some_and(|w| !row.work.same_record(w))
                || sample.working.iter().any(|w| row.work.same_agent(w))
        });
        for work in &sample.working {
            if let Some(row) = self.items.iter_mut().find(|row| row.work.same_agent(work)) {
                if focus.is_some() && row.last_focus_ms != focus {
                    row.rounds += 1;
                    row.last_focus_ms = focus;
                }
            } else if !idle {
                let mut work = work.clone();
                work.at_ms = if self.missed {
                    now
                } else {
                    work.at_ms.max(self.as_of_ms)
                };
                self.items.push(Current {
                    work,
                    rounds: usize::from(focus.is_some()),
                    last_focus_ms: focus,
                });
            }
        }
        self.as_of_ms = now;
        if target.is_none() {
            self.missed = sample.missed;
        }
    }
}

impl State {
    #[cfg(target_os = "macos")]
    pub(crate) fn can_defer_scan(&self, now: i64) -> bool {
        // Leave room for the next poll and its replies before runs go stale.
        self.ongoing.as_ref().is_some_and(|o| !o.missed)
            && self.can_reuse_remote(now.saturating_add(MAX_GAP_MS / 2))
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn can_reuse_remote(&self, now: i64) -> bool {
        self.ongoing.as_ref().is_some_and(|o| !o.stale(now))
            && self
                .timer
                .as_ref()
                .is_some_and(|timer| timer.mode == Mode::Break || timer.active(now).is_some())
    }

    // Between full scans the connected Rex event streams keep these rows
    // current. A local-only snapshot must not close every remote interval.
    pub(crate) fn include_remote(&self, sample: &mut Agents, now: i64) {
        sample.local_only = true;
        if let Some(timer) = &self.timer
            && matches!(timer.mode, Mode::Focus | Mode::Flow)
        {
            if let Some(p) = &timer.agents.parallel
                && !p.stale(now)
            {
                sample.working.extend(
                    p.runs
                        .iter()
                        .filter(|r| r.ended_ms.is_none() && r.work.session_id.contains('@'))
                        .map(|r| r.work.clone()),
                );
            }
        } else if let Some(ongoing) = &self.ongoing
            && !ongoing.stale(now)
        {
            sample.working.extend(
                ongoing
                    .items
                    .iter()
                    .filter(|row| row.work.session_id.contains('@'))
                    .map(|row| row.work.clone()),
            );
        }
        if let Some(timer) = &self.timer {
            sample
                .unavailable_hosts
                .clone_from(&timer.agents.unavailable_hosts);
        }
    }

    pub fn watched_panes(&self) -> Option<BTreeSet<(String, String)>> {
        if self.timer.is_some() || self.attention.awaiting {
            return None;
        }
        let q = &self.attention;
        let watched = self
            .ongoing
            .iter()
            .flat_map(|o| o.items.iter().map(|r| &r.work))
            .chain(q.active.iter().map(|r| &r.work))
            .chain(q.pending.iter().map(|r| &r.actor.work));
        Some(
            watched
                .map(|w| (w.session_id.clone(), w.block_id.clone()))
                .collect(),
        )
    }

    pub fn observing_since(&self, now: i64) -> Option<i64> {
        if self.scope() == "off" {
            return None;
        }
        if let Some(timer) = &self.timer {
            return match timer.mode {
                Mode::Review => None,
                _ => timer.running_since(now),
            };
        }
        // Between a completed break and the next start, only follow records
        // already known at break end. Stop as soon as they settle.
        let last = self.history.last()?;
        if self.attention.awaiting && last.mode == Mode::Break && last.completed {
            return Some(last.ended_ms);
        }
        let q = &self.attention;
        (last.mode == Mode::Break
            && last.completed
            && (!q.pending.is_empty()
                || q.active.iter().any(|a| a.at_break)
                || self
                    .ongoing
                    .as_ref()
                    .is_some_and(|o| !o.items.is_empty() && !o.stale(now))))
        .then_some(last.ended_ms)
    }

    #[cfg(test)]
    pub fn observe(&mut self, since: i64, sample: Agents, source: Source, now: i64) -> bool {
        self.try_observe(since, sample, source, now)
            .expect("valid observation")
    }

    pub fn try_observe(
        &mut self,
        since: i64,
        mut sample: Agents,
        source: Source,
        now: i64,
    ) -> anyhow::Result<bool> {
        if self.observing_since(now) != Some(since) {
            return Ok(false);
        }
        // Reject a replay before it can change any timeline or trigger a save.
        // Late snapshots can still contain unseen work in other panes.
        let stale = self.attention.stale(&source);
        if stale && !matches!(source, Source::Snapshot(_)) {
            return Ok(false);
        }
        let on_break = self.timer.as_ref().is_some_and(|t| t.mode == Mode::Break);
        let resuming = self.attention.awaiting
            && !stale
            && sample
                .working
                .iter()
                .any(|w| self.scope() == "all" || w.session_id == self.scope());
        if resuming {
            // Start at confirmation, never retroactively charge time spent waiting.
            self.apply(super::Action::Quick, now)?;
            if let Some(timer) = &mut self.timer {
                timer.timeline = super::Timeline::started(super::OriginKind::AfterBreak);
            }
            sample.working = sample
                .working
                .into_iter()
                .map(|mut w| {
                    w.at_ms = now;
                    w
                })
                .collect();
        }
        // Parallel also uses the event timestamp as the upper bound of a run.
        #[cfg(target_os = "macos")]
        let source = match source {
            Source::Event(mut work) if resuming => {
                work.at_ms = now;
                Source::Event(work)
            }
            other => other,
        };
        self.attention.update(&sample, &source, on_break, now);
        for (w, _) in &mut sample.reports {
            w.at_ms = w.at_ms.max(if resuming { now } else { since });
        }
        if let Some(timer) = &self.timer
            && matches!(source, Source::Snapshot(_))
        {
            timer.timeline.bound_recovery(&mut sample, now);
        }
        let focus = self
            .timer
            .as_ref()
            .filter(|t| t.tracking_since(now).is_some())
            .map(|t| t.started_ms);
        let ongoing = self.ongoing.get_or_insert_with(Ongoing::default);
        ongoing.update(&sample, &source, now, focus, self.timer.is_none());
        if let Some(timer) = self.timer.as_mut().filter(|_| focus.is_some()) {
            timer.merge(sample, source, now);
            if let Some(p) = &mut timer.agents.parallel {
                for run in p.runs.iter_mut().filter(|r| r.ended_ms.is_none()) {
                    if let Some(row) = ongoing
                        .items
                        .iter()
                        .find(|row| row.work.same_agent(&run.work))
                        && row.rounds > 1
                    {
                        run.span = Some(Span {
                            since_ms: row.work.at_ms,
                            rounds: row.rounds,
                        });
                    }
                }
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::Action;

    fn snapshot(state: &mut State, now: i64, ids: &[&str]) {
        let since = state.observing_since(now).unwrap();
        let sample = Agents {
            observed: true,
            working: ids
                .iter()
                .map(|id| Working {
                    session_id: "session:a".into(),
                    block_id: "block:b".into(),
                    record_id: (*id).into(),
                    app: "Codex".into(),
                    title: String::new(),
                    at_ms: since,
                })
                .collect(),
            ..Agents::default()
        };
        assert!(state.observe(since, sample, Source::Snapshot(now), now));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn recent_observations_allow_one_poll_to_be_skipped_without_extending_a_run() {
        let mut state = State::default();
        state.apply(Action::Quick, 1000).unwrap();
        assert!(!state.can_defer_scan(1000));
        snapshot(&mut state, 1100, &["codex"]);
        assert!(state.can_defer_scan(6100));
        assert!(!state.can_defer_scan(11100));
        assert_eq!(state.timer.as_ref().unwrap().active(16101), None);

        let missing = Agents {
            missed: true,
            ..Agents::default()
        };
        state.observe(1000, missing, Source::Snapshot(17000), 17000);
        assert!(!state.can_defer_scan(17001));
        snapshot(&mut state, 18000, &[]);
        assert!(state.can_defer_scan(18001));
        state.apply(Action::Pause, 19000).unwrap();
        assert!(!state.can_defer_scan(19001));
    }

    #[test]
    fn stop_if_idle_uses_the_whole_round_including_remote_work() {
        for session in ["session:a", "session:a@dev"] {
            let mut state = State::default();
            state.config.stop_if_idle = true;
            state.config.focus_minutes = 1;
            state.config.short_break_minutes = 1;
            state.apply(Action::Quick, 1_000).unwrap();
            let mut sample = Agents {
                observed: true,
                ..Agents::default()
            };
            sample.working.insert(Working {
                session_id: session.into(),
                block_id: "block:b".into(),
                record_id: "child".into(),
                app: "Codex".into(),
                title: String::new(),
                at_ms: 1_000,
            });
            assert!(state.observe(1_000, sample, Source::Snapshot(1_000), 1_000));
            snapshot(&mut state, 5_000, &[]);
            snapshot(&mut state, 60_000, &[]);
            assert_eq!(state.timer.as_ref().unwrap().active(60_000), Some(0));
            state.expire(61_000).unwrap();
            assert!(!state.history[0].stopped_idle);
            assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Break);
            state.expire(121_000).unwrap();
            snapshot(&mut state, 122_000, &[]);
            state.expire(181_000).unwrap();
            assert!(state.timer.is_none());
            assert!(state.history[2].stopped_idle);
        }
    }

    #[test]
    fn local_refresh_keeps_only_confirmed_remote_work_in_the_current_focus() {
        let mut state = State::default();
        state.apply(Action::Quick, 1000).unwrap();
        let work = Working {
            session_id: "session:remote@dev".into(),
            block_id: "block:b".into(),
            app: "Codex".into(),
            title: "remote work".into(),
            record_id: "child".into(),
            at_ms: 1000,
        };
        let mut all = Agents::default();
        all.working.insert(work.clone());
        all.working.insert(Working {
            session_id: "session:local".into(),
            ..work
        });
        state.observe(1000, all, Source::Snapshot(1000), 1100);
        let timer = state.timer.as_ref().unwrap();
        assert_eq!(
            (timer.active(1100), timer.remote_active(1100)),
            (Some(2), Some(1))
        );
        let mut local = Agents::default();
        state.include_remote(&mut local, 6000);
        assert_eq!(local.working.len(), 1);
        state.observe(1000, local, Source::Snapshot(6000), 6100);
        let timer = state.timer.as_ref().unwrap();
        assert_eq!(
            (timer.active(6100), timer.remote_active(6100)),
            (Some(1), Some(1))
        );
        assert_eq!(timer.agents.parallel.as_ref().unwrap().runs.len(), 2);
        let mut stale = Agents::default();
        state.include_remote(&mut stale, 30000);
        assert!(stale.working.is_empty());
        state.apply(Action::Pause, 7000).unwrap();
        assert_eq!(state.timer.as_ref().unwrap().remote_active(7200), None);
    }

    #[test]
    fn across_a_break_only_continuous_work_carries_into_the_next_flow() {
        let mut state = State::default();
        state.config.auto_focus = false;
        state.config.short_break_minutes = 1;
        state.apply(Action::Quick, 1000).unwrap();
        snapshot(&mut state, 1000, &["parent", "child"]);
        state.apply(Action::Complete, 6000).unwrap();
        assert!(!state.observe(1000, Agents::default(), Source::Snapshot(5000), 6001));
        for now in (6000..66000).step_by(5000) {
            snapshot(&mut state, now, &["parent"]);
        }
        assert!(state.expire(66000).unwrap());
        assert!(state.history[1].agents.working.is_empty());
        snapshot(&mut state, 70000, &["parent", "child"]);
        assert_eq!(state.ongoing.as_ref().unwrap().items.len(), 1);
        assert_eq!(
            state.watched_panes(),
            Some([("session:a".into(), "block:b".into())].into())
        );
        let mut restored: State =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        restored
            .apply(
                Action::Start {
                    flow: true,
                    minutes: None,
                    task: None,
                },
                71000,
            )
            .unwrap();
        for now in [71000, 76000] {
            snapshot(&mut restored, now, &["parent", "child"]);
        }
        restored.apply(Action::Stop { note: None }, 80000).unwrap();
        let p = restored
            .history
            .last()
            .unwrap()
            .agents
            .parallel
            .as_ref()
            .unwrap();
        let parent = p
            .runs
            .iter()
            .find(|r| r.work.record_id == "parent")
            .unwrap();
        assert_eq!(
            parent.span,
            Some(Span {
                since_ms: 1000,
                rounds: 2
            })
        );
        assert_eq!(parent.work.at_ms, 71000);
        assert!(
            p.runs
                .iter()
                .find(|r| r.work.record_id == "child")
                .unwrap()
                .span
                .is_none()
        );
        assert_eq!(p.overlap_ms, 9000);
        let day = restored.today(80000).unwrap().totals;
        assert_eq!((day.focus_ms, day.break_ms), (14000, 60000));
        assert!(restored.ongoing.is_none());
    }

    #[test]
    fn automatic_focus_resamples_all_panes_and_preserves_continuous_runs() {
        let mut state = State::default();
        state.config.short_break_minutes = 1;
        state.apply(Action::Quick, 1000).unwrap();
        snapshot(&mut state, 1000, &["parent", "finished"]);
        state.apply(Action::Complete, 6000).unwrap();
        for now in (6000..66000).step_by(5000) {
            snapshot(&mut state, now, &["parent"]);
        }
        assert!(state.expire(66000).unwrap());
        assert_eq!(state.watched_panes(), None);
        assert!(!state.observe(6000, Agents::default(), Source::Snapshot(65000), 66001));
        snapshot(&mut state, 66500, &["parent", "new"]);
        let t = state.timer.as_ref().unwrap();
        assert_eq!(t.active(66500), Some(2));
        let runs = &t.agents.parallel.as_ref().unwrap().runs;
        let parent = runs.iter().find(|r| r.work.record_id == "parent").unwrap();
        assert_eq!(parent.work.at_ms, 66000);
        assert_eq!(
            parent.span,
            Some(Span {
                rounds: 2,
                since_ms: 1000
            })
        );
        assert_eq!(
            runs.iter()
                .find(|r| r.work.record_id == "new")
                .unwrap()
                .span,
            None
        );
        assert!(state.history[1].agents.working.is_empty());
    }

    #[test]
    fn missing_data_and_pause_do_not_imply_continuity() {
        let mut state = State::default();
        state.apply(Action::Quick, 1000).unwrap();
        snapshot(&mut state, 1000, &["worker"]);
        state.apply(Action::Complete, 2000).unwrap();
        snapshot(&mut state, 3000, &["worker"]);
        snapshot(&mut state, 30000, &["worker"]);
        let item = &state.ongoing.as_ref().unwrap().items[0];
        assert_eq!((item.work.at_ms, item.rounds), (30000, 0));
        state.apply(Action::Pause, 31000).unwrap();
        assert!(state.ongoing.is_none());
        assert!(state.observing_since(32000).is_none());
    }
}
