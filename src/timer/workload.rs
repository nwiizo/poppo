//! Wall time with pending requests, grouped by concurrent Working reports.
use super::{Entry, Lang, format_duration};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
pub struct Workload {
    pub by_active: BTreeMap<usize, Time>,
    /// A breakdown within unknown_ms. Another host may have more work.
    pub partial_by_active: BTreeMap<usize, Time>,
    pub unknown_ms: i64,
}

#[derive(Default, Serialize)]
pub struct Time {
    pub elapsed_ms: i64,
    pub waiting_ms: i64,
}

#[derive(Default)]
struct Counts {
    active: i64,
    waiting: i64,
    gap: i64,
    paused: i64,
}

impl Workload {
    pub fn add(&mut self, e: &Entry) {
        let Some(parallel) = &e.agents.parallel else {
            self.unknown_ms += e.elapsed_ms;
            return;
        };
        let partial =
            (e.agents.missed || parallel.incomplete || !e.agents.unavailable_hosts.is_empty())
                && e.timeline.gaps.is_empty();
        let start = e.start();
        let end = e.ended_ms;
        if end <= start || (e.timeline.pauses.is_empty() && end - start != e.elapsed_ms) {
            self.unknown_ms += e.elapsed_ms;
            return;
        }
        // A count rather than a sum of individual waits handles simultaneous requests.
        let mut changes = BTreeMap::<i64, Counts>::new();
        let mut interval = |from: i64, to: i64, field: fn(&mut Counts) -> &mut i64| {
            let (a, b) = (from.max(start), to.min(end));
            if a < b {
                *field(changes.entry(a).or_default()) += 1;
                *field(changes.entry(b).or_default()) -= 1;
            }
        };
        for run in &parallel.runs {
            interval(
                run.work.at_ms,
                run.ended_ms.unwrap_or(parallel.as_of_ms),
                |d| &mut d.active,
            );
        }
        for wait in &e.timeline.waits {
            interval(wait.work.at_ms, wait.ended_ms.unwrap_or(end), |d| {
                &mut d.waiting
            });
        }
        for gap in &e.timeline.gaps {
            interval(
                gap.interval.started_ms,
                gap.interval.ended_ms.unwrap_or(end),
                |d| &mut d.gap,
            );
        }
        for pause in &e.timeline.pauses {
            interval(pause.started_ms, pause.ended_ms.unwrap_or(end), |d| {
                &mut d.paused
            });
        }
        changes.entry(end).or_default();
        let mut current = Counts::default();
        let mut previous = start;
        for (at, delta) in changes {
            let ms = at - previous;
            if current.paused == 0 && ms > 0 {
                let buckets = if current.gap > 0 || partial {
                    self.unknown_ms += ms;
                    &mut self.partial_by_active
                } else {
                    &mut self.by_active
                };
                let bucket = buckets.entry(current.active as usize).or_default();
                bucket.elapsed_ms += ms;
                if current.waiting > 0 {
                    bucket.waiting_ms += ms;
                }
            }
            current.active += delta.active;
            current.waiting += delta.waiting;
            current.paused += delta.paused;
            current.gap += delta.gap;
            previous = at;
        }
    }
    pub fn lines(&self, lang: Lang) -> Vec<String> {
        let mut lines = Vec::new();
        let rows = |buckets: &BTreeMap<usize, Time>, label: &str| {
            buckets
                .iter()
                .map(|(count, time)| {
                    format!(
                        "{} {} · {} {} · {} {}",
                        label,
                        count,
                        lang.pick("計測", "Elapsed"),
                        format_duration(time.elapsed_ms),
                        lang.pick("確認待ち", "Waiting"),
                        format_duration(time.waiting_ms)
                    )
                })
                .collect::<Vec<_>>()
        };
        lines.extend(rows(
            &self.by_active,
            lang.pick("同時稼働", "Active agents"),
        ));
        if self.unknown_ms > 0 {
            lines.push(format!(
                "{} {}",
                lang.pick("総数不明", "Unknown total"),
                format_duration(self.unknown_ms)
            ));
            lines.extend(rows(
                &self.partial_by_active,
                lang.pick("  うち観測できた稼働", "  Of which, observed active"),
            ));
        }
        lines
    }
}
