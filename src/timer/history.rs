//! Finished rounds belong to the local day on which they ended.
use super::{Entry, Lang, Mode, State, format_time, parse_date};
use anyhow::Result;
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use serde::Serialize;
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug)]
pub enum Period {
    Day(Date),
    Quarter { year: i16, number: i8 },
}

impl Period {
    pub fn date(value: &str) -> Result<Self, String> {
        parse_date(value).map(Self::Day)
    }

    pub fn quarter(value: &str) -> Result<Self, String> {
        if let Some((year, number)) = value.split_once("-Q")
            && year.len() == 4
            && year.bytes().all(|b| b.is_ascii_digit())
            && let Ok(year) = year.parse::<i16>()
            && number.len() == 1
            && let Ok(number @ 1..=4) = number.parse::<i8>()
        {
            return Ok(Self::Quarter { year, number });
        }
        Err("四半期は YYYY-Q1 〜 YYYY-Q4 で指定してください".into())
    }

    fn contains(self, date: Date) -> bool {
        match self {
            Self::Day(day) => date == day,
            Self::Quarter { year, number } => {
                date.year() == year && (date.month() - 1) / 3 + 1 == number
            }
        }
    }
}

impl fmt::Display for Period {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Day(date) => date.fmt(f),
            Self::Quarter { year, number } => write!(f, "{year:04}-Q{number}"),
        }
    }
}

pub fn format_duration(ms: i64) -> String {
    if ms >= 3_600_000 {
        format!(
            "{}:{:02}:{:02}",
            ms / 3_600_000,
            ms / 60_000 % 60,
            ms / 1000 % 60
        )
    } else {
        format_time(ms)
    }
}

#[derive(Default, Serialize)]
pub struct Totals {
    pub focus_ms: i64,
    pub review_ms: i64,
    pub break_ms: i64,
    pub completed: usize,
}

impl Totals {
    fn add(&mut self, entry: &Entry) {
        let total = match entry.mode {
            Mode::Focus | Mode::Flow => &mut self.focus_ms,
            Mode::Review => &mut self.review_ms,
            Mode::Break => &mut self.break_ms,
        };
        *total = total.saturating_add(entry.elapsed_ms);
        if entry.completed && entry.mode != Mode::Break {
            self.completed += 1;
        }
    }
}

#[derive(Serialize)]
pub struct SessionTime<'a> {
    pub session_id: &'a str,
    pub name: &'a str,
    pub active_ms: Option<i64>,
    pub partial: bool,
}

impl SessionTime<'_> {
    pub fn duration(&self, lang: Lang) -> String {
        match self.active_ms {
            None => lang.pick("不明", "Unknown").into(),
            Some(ms) if self.partial => format!("≥ {}", format_duration(ms)),
            Some(ms) => format_duration(ms),
        }
    }
}

#[derive(Default, Serialize)]
pub struct Report<'a> {
    pub workload: super::workload::Workload,
    #[serde(flatten)]
    pub totals: Totals,
    pub entries: Vec<&'a Entry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<BTreeMap<String, Totals>>,
    pub sessions: Vec<SessionTime<'a>>,
    pub sessions_incomplete: bool,
}

#[derive(Default)]
struct Activity<'a> {
    name: Option<&'a str>,
    intervals: Vec<(i64, i64)>,
    partial: bool,
}

impl Activity<'_> {
    // Rex may report multiple overlapping panes in any order. Timer pause
    // and finish already close their runs, so gaps remain uncharged.
    fn duration(&mut self) -> Option<i64> {
        self.intervals.sort_unstable();
        let mut until = self.intervals.first()?.0;
        let mut total = 0i64;
        for &(start, end) in &self.intervals {
            if end > until {
                total = total.saturating_add(end.saturating_sub(start.max(until)));
                until = end;
            }
        }
        Some(total)
    }
}

impl State {
    pub fn report(&self, period: Period) -> Result<Report<'_>> {
        let tz = TimeZone::system();
        let mut report = Report::default();
        if matches!(period, Period::Quarter { .. }) {
            report.days = Some(BTreeMap::new());
        }
        let mut sessions = BTreeMap::<&str, Activity>::new();
        for entry in self.history.iter().rev() {
            let date = Timestamp::from_millisecond(entry.ended_ms)?
                .to_zoned(tz.clone())
                .date();
            if !period.contains(date) {
                continue;
            }
            report.totals.add(entry);
            if let Some(days) = &mut report.days {
                // Keep a quarter bounded to at most 92 rows in the web view.
                days.entry(date.to_string()).or_default().add(entry);
            } else {
                report.entries.push(entry);
            }
            if !matches!(entry.mode, Mode::Focus | Mode::Flow) {
                continue;
            }
            report.workload.add(entry);
            let agents = &entry.agents;
            report.sessions_incomplete |= agents.missed
                || !agents.unavailable_hosts.is_empty()
                || !entry.timeline.gaps.is_empty();
            let mut observe = |id, interval: Option<(i64, i64)>| {
                let activity = sessions.entry(id).or_default();
                if activity.name.is_none() {
                    activity.name = agents
                        .sessions
                        .get(id)
                        .map(String::as_str)
                        .filter(|s| !s.is_empty());
                }
                if let Some(interval) = interval {
                    activity.intervals.push(interval);
                } else {
                    activity.partial = true;
                }
            };
            if let Some(p) = &agents.parallel {
                report.sessions_incomplete |= p.incomplete;
                for run in &p.runs {
                    let from = run.work.at_ms.max(entry.start());
                    let to = run.ended_ms.unwrap_or(p.as_of_ms).min(entry.ended_ms);
                    report.sessions_incomplete |= run.ended_ms.is_none() || to < from;
                    observe(
                        run.work.session_id.as_str(),
                        (from <= to).then_some((from, to)),
                    );
                }
            }
            // Old Working snapshots can coexist with later, timed runs.
            for work in agents.unmeasured() {
                report.sessions_incomplete = true;
                observe(work.session_id.as_str(), None);
            }
        }
        report.sessions = sessions
            .into_iter()
            .map(|(session_id, mut activity)| SessionTime {
                session_id,
                name: activity.name.unwrap_or(session_id),
                active_ms: activity.duration(),
                partial: activity.partial,
            })
            .collect();
        report
            .sessions
            .sort_by_key(|s| std::cmp::Reverse(s.active_ms));
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_runs_match_an_independent_tick_count() {
        // All pairs of half-open intervals on seven ticks, including either
        // order, ties, empty intervals, gaps, containment and touching ends.
        let intervals: Vec<_> = (0..=7).flat_map(|a| (a..=7).map(move |b| (a, b))).collect();
        for &(a, b) in &intervals {
            for &(c, d) in &intervals {
                let expected = (0..7)
                    .filter(|t| (a..b).contains(t) || (c..d).contains(t))
                    .count();
                let mut activity = Activity {
                    intervals: vec![(a, b), (c, d)],
                    ..Activity::default()
                };
                assert_eq!(
                    activity.duration(),
                    Some(expected as i64),
                    "{a}..{b}, {c}..{d}"
                );
            }
        }
    }
}
