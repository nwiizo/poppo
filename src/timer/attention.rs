//! A completion belongs to one observed turn, never to every copy of a Rex report.
use super::{Agents, ReportState, Source, Working};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Attention {
    pub reviews: Vec<ReviewItem>,
    pub pending: Vec<Request>,
    pub active: Vec<Participant>,
    pub returned: bool,
    pub awaiting: bool,
    pub incomplete: bool,
    next_id: u64,
    observed_ms: i64,
    returned_ms: Option<i64>,
    // At most one watermark per completed agent in the current running segment.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    completed: Vec<Working>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Participant {
    pub work: Working,
    pub session: String,
    pub pane: String,
    pub at_break: bool,
    pub unknown: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Request {
    #[serde(flatten)]
    pub actor: Participant,
    pub kind: ReportState,
    pub since_ms: i64,
}

#[derive(Serialize, Deserialize)]
pub struct ReviewItem {
    pub id: u64,
    #[serde(flatten)]
    pub actor: Participant,
    pub completed_ms: i64,
    pub during_break: bool,
    pub evidence: Option<String>,
}

impl Participant {
    fn new(work: &Working, sample: &Agents) -> Self {
        let mut item = Self {
            work: work.clone(),
            session: String::new(),
            pane: String::new(),
            at_break: false,
            unknown: false,
        };
        item.refresh(work, sample);
        item
    }
    fn refresh(&mut self, work: &Working, sample: &Agents) {
        self.unknown = false;
        if !work.title.is_empty() {
            self.work.title.clone_from(&work.title);
        }
        if let Some(label) = sample
            .sessions
            .get(&work.session_id)
            .filter(|s| !s.is_empty())
        {
            self.session.clone_from(label);
        }
        if let Some(label) = sample.panes.get(&work.block_id).filter(|s| !s.is_empty()) {
            self.pane.clone_from(label);
        }
        if (self.pane.is_empty() || self.pane == "shell")
            && let Some(title) = sample.titles.get(&work.block_id)
        {
            self.pane.clone_from(title);
        }
    }
    pub fn label(&self) -> String {
        let w = &self.work;
        let session = if self.session.is_empty() {
            &w.session_id
        } else {
            &self.session
        };
        let pane = if self.pane.is_empty() {
            &w.block_id
        } else {
            &self.pane
        };
        let mut label = format!("{} · {session} / {pane}", w.app);
        if !w.title.is_empty() && w.title != *pane {
            label.push_str(" · ");
            label.push_str(&w.title);
        }
        label
    }
}

impl Attention {
    // Keep reconciliation state out of the public CLI response and WebKit payload.
    pub fn handoff(&self) -> impl Serialize + '_ {
        #[derive(Serialize)]
        struct Handoff<'a> {
            pending: &'a [Request],
            reviews: &'a [ReviewItem],
            active: &'a [Participant],
            awaiting: bool,
            returned: bool,
            incomplete: bool,
        }
        Handoff {
            pending: &self.pending,
            reviews: &self.reviews,
            active: &self.active,
            awaiting: self.awaiting,
            returned: self.returned,
            incomplete: self.incomplete,
        }
    }

    pub fn start_segment(&mut self) {
        self.completed.clear();
        self.awaiting = false;
    }

    pub fn return_from_break(&mut self, end: i64, wait: bool) {
        self.returned = true;
        self.returned_ms = Some(end);
        self.awaiting = wait;
    }

    pub fn begin_break(&mut self) {
        self.returned = false;
        self.returned_ms = None;
        for item in &mut self.reviews {
            item.during_break = false;
        }
        for a in &mut self.active {
            a.at_break = !a.unknown;
        }
        for request in &mut self.pending {
            request.actor.at_break = true;
        }
    }

    pub fn clear_transient(&mut self) {
        self.start_segment();
        self.returned_ms = None;
        self.active.clear();
        self.pending.clear();
        self.returned = false;
        self.incomplete = false;
        self.observed_ms = 0;
    }

    pub fn reviewed(&mut self, id: u64) -> Result<()> {
        let index = self
            .reviews
            .iter()
            .position(|item| item.id == id)
            .context("Review item not found")?;
        self.reviews.remove(index);
        Ok(())
    }

    pub fn evidence(&mut self, id: u64, url: String) -> Result<()> {
        ensure!(
            valid_link(&url),
            "Expected an HTTPS link without credentials"
        );
        self.reviews
            .iter_mut()
            .find(|item| item.id == id)
            .context("Review item not found")?
            .evidence = Some(url);
        Ok(())
    }

    fn replayed(&self, w: &Working) -> bool {
        self.completed
            .iter()
            .any(|last| last.same_agent(w) && last.at_ms >= w.at_ms)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn stale_event(&self, work: &Working) -> bool {
        self.replayed(work)
            || self
                .active
                .iter()
                .any(|a| a.work.same_agent(work) && a.work.at_ms > work.at_ms)
            || self
                .pending
                .iter()
                .any(|p| p.actor.work.same_agent(work) && p.since_ms > work.at_ms)
    }

    pub fn stale(&self, source: &Source) -> bool {
        match source {
            Source::Snapshot(start) => *start < self.observed_ms,
            #[cfg(target_os = "macos")]
            Source::Event(work) => self.stale_event(work),
        }
    }

    pub fn update(&mut self, sample: &Agents, source: &Source, on_break: bool, now: i64) {
        let target: Option<&Working> = match source {
            Source::Snapshot(_) => None,
            #[cfg(target_os = "macos")]
            Source::Event(w) => Some(w),
        };
        if self.stale(source) {
            return;
        }
        self.observed_ms = now;
        if target.is_none() {
            self.incomplete = sample.missed || !sample.unavailable_hosts.is_empty();
        }
        // Removal and unavailable hosts are unknown, not successful completions.
        let covered = |w: &Working| {
            target.map_or(!(sample.local_only && w.session_id.contains('@')), |t| {
                t.same_record(w)
            })
        };
        for a in self
            .active
            .iter_mut()
            .chain(self.pending.iter_mut().map(|r| &mut r.actor))
        {
            if covered(&a.work) {
                a.unknown = true;
            }
        }
        for work in &sample.working {
            if sample.local_only && work.session_id.contains('@') {
                continue;
            }
            if self.replayed(work) {
                continue;
            }
            self.working(work, sample);
        }
        for (work, kind) in &sample.reports {
            if *kind != ReportState::Unknown && !sample.working.iter().any(|w| w.same_agent(work)) {
                self.report(work, *kind, sample, on_break);
            }
        }
        self.pending.sort_by_key(|p| p.since_ms);
    }

    fn working(&mut self, work: &Working, sample: &Agents) {
        let waiting = self
            .pending
            .iter()
            .position(|p| p.actor.work.same_agent(work));
        let resumed = waiting.map(|i| self.pending.remove(i).actor);
        if let Some(item) = self.active.iter_mut().find(|a| a.work.same_agent(work)) {
            item.refresh(work, sample);
        } else if let Some(mut actor) = resumed {
            actor.refresh(work, sample);
            actor.work.at_ms = work.at_ms;
            actor.at_break = false;
            self.active.push(actor);
        } else {
            self.active.push(Participant::new(work, sample));
        }
    }
    fn report(&mut self, work: &Working, kind: ReportState, sample: &Agents, on_break: bool) {
        let active = self.active.iter().position(|a| a.work.same_agent(work));
        let pending = self
            .pending
            .iter()
            .position(|p| p.actor.work.same_agent(work));
        if active.is_some_and(|i| self.active[i].work.at_ms > work.at_ms)
            || pending.is_some_and(|i| self.pending[i].since_ms > work.at_ms)
            || self.replayed(work)
        {
            return;
        }
        if let Some(i) = pending
            && self.pending[i].kind == kind
        {
            self.pending[i].actor.refresh(work, sample);
            self.pending[i].since_ms = work.at_ms;
            return;
        }
        let previous = active
            .map(|i| self.active.remove(i))
            .or_else(|| pending.map(|i| self.pending.remove(i).actor));
        if kind == ReportState::Done && previous.is_none() {
            return;
        }
        let mut actor = previous.unwrap_or_else(|| Participant::new(work, sample));
        actor.refresh(work, sample);
        let at_return = self.returned && self.returned_ms.is_some_and(|at| work.at_ms <= at);
        if kind == ReportState::Done {
            self.completed.retain(|last| !last.same_agent(work));
            self.completed.push(work.clone());
            let Some(id) = self.next_id.checked_add(1) else {
                return;
            };
            self.next_id = id;
            self.reviews.push(ReviewItem {
                id,
                during_break: (on_break || at_return) && actor.at_break,
                actor,
                completed_ms: work.at_ms,
                evidence: None,
            });
        } else {
            actor.at_break = on_break || at_return;
            self.pending.push(Request {
                actor,
                kind,
                since_ms: work.at_ms,
            });
        }
    }
}

// Links are explicitly supplied by a user or CI. No URL is fetched on receipt.
pub fn valid_link(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.len() <= 253
        && host.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && url.len() <= 2048
        && url
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b"\\<>\"".contains(&b))
}
