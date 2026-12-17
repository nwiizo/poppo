use super::{Agents, Working};
use serde::{Deserialize, Serialize};

// A scan covers the entire configured scope. An event only changes one record.
pub enum Source {
    Snapshot(i64),
    #[cfg(target_os = "macos")]
    Event(Working),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    #[serde(flatten)]
    pub work: Working,
    pub ended_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<super::ongoing::Span>,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parallel {
    pub runs: Vec<Run>,
    pub peak: usize,
    pub overlap_ms: i64,
    pub as_of_ms: i64,
    pub incomplete: bool,
}

impl Working {
    pub(super) fn same_record(&self, other: &Self) -> bool {
        self.session_id == other.session_id
            && self.block_id == other.block_id
            && self.record_id == other.record_id
    }

    pub(super) fn same_agent(&self, other: &Self) -> bool {
        self.same_record(other) && self.app == other.app
    }
}

impl Parallel {
    pub fn active(&self) -> usize {
        self.runs.iter().filter(|r| r.ended_ms.is_none()).count()
    }

    // Three missed 5 s scans can indicate sleep, an app exit, or a lost connection.
    pub fn stale(&self, now: i64) -> bool {
        now.saturating_sub(self.as_of_ms) > super::ongoing::MAX_GAP_MS
    }

    // Snapshots can report work which started between scans or close a run
    // at its last valid observation. Count each overlapping millisecond once.
    fn measure(&mut self, now: i64) {
        self.as_of_ms = now;
        self.peak = self.peak.max(self.active());
        let mut changes = Vec::with_capacity(self.runs.len() * 2);
        for run in &self.runs {
            let end = run.ended_ms.unwrap_or(now);
            if end > run.work.at_ms {
                changes.push((run.work.at_ms, 1));
                changes.push((end, -1));
            }
        }
        changes.sort_unstable();
        let mut previous = 0;
        let mut count = 0;
        self.overlap_ms = 0;
        for (time, change) in changes {
            if count >= 2 {
                self.overlap_ms += time - previous;
            }
            count += change;
            previous = time;
        }
    }

    fn close(&mut self, now: i64) {
        for run in &mut self.runs {
            run.ended_ms.get_or_insert(now);
        }
        self.measure(now);
    }
}

impl Agents {
    pub(super) fn suspend(&mut self, now: i64) {
        self.finish_runs(now);
        if let Some(p) = &mut self.parallel {
            p.incomplete = true;
        }
    }

    pub(super) fn finish_runs(&mut self, now: i64) {
        if let Some(p) = &mut self.parallel {
            if p.active() > 0 && p.stale(now) {
                self.missed = true;
                p.close(p.as_of_ms);
            } else {
                p.close(now);
            }
        }
    }

    pub(super) fn reconcile(&mut self, sample: &Agents, source: Source, now: i64) {
        let p = self.parallel.get_or_insert_with(|| Parallel {
            incomplete: true,
            ..Parallel::default()
        });
        // An event received while a scan was running is newer than its results.
        let target: Option<&Working> = match &source {
            Source::Snapshot(start) if *start < p.as_of_ms => return,
            Source::Snapshot(_) => None,
            #[cfg(target_os = "macos")]
            Source::Event(record) => Some(record),
        };
        let gap = p.as_of_ms != 0 && p.stale(now);
        if gap {
            if p.active() > 0 {
                self.missed = true;
            }
            p.close(p.as_of_ms);
            p.incomplete = true;
        }
        let previous = p.as_of_ms;
        let at = target.map_or(now, |record| record.at_ms.min(now).max(previous));
        if target.is_none() {
            p.incomplete = sample.missed;
        }
        for run in p.runs.iter_mut().filter(|r| r.ended_ms.is_none()) {
            if target.is_none_or(|record| record.same_record(&run.work))
                && !sample.working.iter().any(|w| w.same_agent(&run.work))
            {
                let unavailable = run
                    .work
                    .session_id
                    .split_once('@')
                    .is_some_and(|(_, host)| sample.unavailable_hosts.iter().any(|h| h == host));
                run.ended_ms = Some(if sample.missed || unavailable {
                    previous
                } else {
                    at
                });
            }
        }
        for work in &sample.working {
            if let Some(run) = p
                .runs
                .iter_mut()
                .find(|r| r.ended_ms.is_none() && r.work.same_agent(work))
            {
                if run.work.title.is_empty() {
                    run.work.title.clone_from(&work.title);
                }
                continue;
            }
            let mut work = work.clone();
            work.at_ms = if gap {
                now
            } else {
                work.at_ms.max(previous).min(at)
            };
            p.runs.push(Run {
                work,
                ended_ms: None,
                span: None,
            });
        }
        p.measure(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(block: &str, at_ms: i64) -> Working {
        Working {
            at_ms,
            session_id: "session:a".into(),
            block_id: block.into(),
            app: "Codex".into(),
            title: String::new(),
            record_id: String::new(),
        }
    }

    #[test]
    fn an_unavailable_snapshot_does_not_count_the_unobserved_gap() {
        let mut a = Agents::default();
        let pair = Agents {
            observed: true,
            working: [work("a", 1000), work("b", 1000)].into(),
            ..Agents::default()
        };
        a.reconcile(&pair, Source::Snapshot(1000), 1400);
        a.reconcile(&pair, Source::Snapshot(6000), 6500);
        let failure = Agents {
            missed: true,
            ..Agents::default()
        };
        a.reconcile(&failure, Source::Snapshot(11000), 11500);
        let p = a.parallel.as_ref().unwrap();
        assert!(p.incomplete);
        assert_eq!(p.active(), 0);
        assert_eq!(p.overlap_ms, 5500);
        a.reconcile(&pair, Source::Snapshot(35000), 35500);
        assert_eq!(a.parallel.as_ref().unwrap().runs[2].work.at_ms, 35500);
        a.suspend(60000);
        assert_eq!(a.parallel.unwrap().overlap_ms, 5500);
        assert!(a.missed);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn event_ends_one_pane_and_an_older_scan_cannot_bring_it_back() {
        let mut a = Agents::default();
        let pair = Agents {
            observed: true,
            working: [work("a", 1000), work("b", 1000)].into(),
            ..Agents::default()
        };
        a.reconcile(&pair, Source::Snapshot(1000), 1000);
        a.reconcile(&Agents::default(), Source::Event(work("b", 2000)), 2050);
        a.reconcile(&pair, Source::Snapshot(1900), 2500);
        let p = a.parallel.unwrap();
        assert_eq!((p.active(), p.peak, p.overlap_ms), (1, 2, 1000));
        assert_eq!(p.runs[1].ended_ms, Some(2000));
    }
}
