use super::{Record, activity::agent_name, command_on, remote, valid_id};
use crate::{
    store,
    timer::{Agents, Origin, OriginKind, ReportState, Working},
};
use anyhow::{Context, Result};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Stdio},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

fn terminal<'a>(data: &'a Value, scope: &str, host: &str) -> Option<(String, &'a Value)> {
    let outer = &data["payload"];
    let session = outer["session_id"].as_str()?;
    let block = &outer["event"]["payload"];
    let block_id = block["block_id"].as_str()?;
    if !valid_id(session, "session:")
        || !valid_id(block_id, "block:")
        || data["type"] != "session_event"
        || outer["event"]["type"] != "block_event"
        || block["creator_name"] != "com.superlogical.terminal"
    {
        return None;
    }
    let session = remote::qualify(session, host);
    (scope == "all" || scope == session).then_some((session, block))
}

fn status_event(
    session: &str,
    block: &Value,
    since: i64,
    started_here: bool,
) -> Option<(Working, Option<ReportState>)> {
    let change = &block["payload"];
    let block_id = block["block_id"].as_str()?;
    let mut record: Record = serde_json::from_value(change["record"].clone()).ok()?;
    if record.id.is_empty() {
        record.id = change["id"].as_str().unwrap_or_default().into();
    }
    Some((
        // The report that triggered the timer necessarily predates the
        // transaction by a few milliseconds. Include it at the start.
        record.observation(session, block_id, since, started_here)?,
        (record.state != "working").then(|| record.report_state()),
    ))
}

// A foreground process can return after running a tool. Remember recent
// agent PIDs even during breaks, so returning to it cannot start a timer.
#[derive(Default)]
struct Launches {
    processes: VecDeque<(String, u64)>,
    working: BTreeMap<(String, String), &'static str>,
}

impl Launches {
    // Subscribe before reading the current reports. Queueing events during
    // this one-off read avoids a gap when Poppo starts or reconnects.
    fn on_connect(&mut self, scope: &str, host: &str) -> Result<()> {
        let Some(state) = store::load()? else {
            return Ok(());
        };
        if !state.config.auto_start || state.scope() != scope {
            return Ok(());
        }
        let mut sessions = remote::list(host)?;
        sessions
            .sessions
            .retain(|s| scope == "all" || s.session_id == scope);
        let sample = super::activity::observe_sessions(sessions, scope, 0, None);
        let latest = sample
            .working
            .iter()
            .filter_map(|work| {
                let app = agent_name(&work.app)?;
                self.working
                    .insert((work.block_id.clone(), work.record_id.clone()), app);
                Some(work)
            })
            .max_by_key(|work| work.at_ms);
        if let Some(work) = latest {
            store::agent_launched(
                Origin {
                    kind: OriginKind::Working,
                    session_id: work.session_id.clone(),
                    block_id: work.block_id.clone(),
                    pane: sample
                        .panes
                        .get(&work.block_id)
                        .cloned()
                        .unwrap_or_default(),
                },
                Some(work.at_ms),
            )?;
        }
        Ok(())
    }

    fn new_agent(&mut self, block: &Value) -> bool {
        let Some(id) = block["block_id"].as_str() else {
            return false;
        };
        let change = &block["payload"];
        match block["name"].as_str() {
            Some("program_status_changed") => {
                let record = &change["record"];
                let child = record["id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .or_else(|| change["id"].as_str())
                    .unwrap_or_default();
                let key = (id.to_owned(), child.to_owned());
                let app = record["effective_app"]
                    .as_str()
                    .or_else(|| record["app"].as_str())
                    .and_then(agent_name);
                // New turns in an existing pane do not change the process.
                // Track the edge even while paused or on break, so progress
                // reports for that same turn cannot undo a manual stop.
                if record["state"] == "working"
                    && let Some(app) = app
                {
                    return self.working.insert(key, app) != Some(app);
                }
                self.working.remove(&key);
                return false;
            }
            Some("program_status_removed") => {
                if let Some(ids) = change["ids"].as_array() {
                    for child in ids.iter().filter_map(Value::as_str) {
                        self.working.remove(&(id.to_owned(), child.to_owned()));
                    }
                }
                return false;
            }
            Some("process_changed") => {}
            _ => return false,
        }
        let process = &block["payload"]["foreground"];
        let Some(pid) = process["pid"].as_u64().filter(|p| *p > 0) else {
            return false;
        };
        let agent = ["script", "invoked_path", "argv0", "name"]
            .iter()
            .filter_map(|key| process[key].as_str())
            .filter_map(|path| Path::new(path).file_name()?.to_str())
            .any(|name| {
                let name = name.strip_suffix(".js").unwrap_or(name);
                !name.eq_ignore_ascii_case("cursor") && agent_name(name).is_some()
            });
        if !agent
            || self
                .processes
                .iter()
                .any(|(pane, seen)| pane == id && *seen == pid)
        {
            return false;
        }
        if self.processes.len() == 256 {
            self.processes.pop_front();
        }
        self.processes.push_back((id.to_owned(), pid));
        true
    }
}

#[derive(Default)]
pub struct Monitor {
    streams: BTreeMap<String, Subscription>,
    scope: String,
    auto_start: bool,
    since: Option<i64>,
    last_full: Option<Instant>,
    scanned_last_poll: bool,
    hosts: BTreeSet<String>,
    retries: BTreeMap<String, Retry>,
}

struct Retry {
    at: Instant,
    delay: Duration,
}

impl Retry {
    fn failed(previous: Option<&Self>, now: Instant) -> Self {
        let delay = previous.map_or(Duration::from_secs(60), |retry| {
            (retry.delay * 2).min(Duration::from_secs(300))
        });
        Self {
            at: now + delay,
            delay,
        }
    }
}

impl Monitor {
    pub fn refresh(&mut self) -> Result<()> {
        let Some(state) = store::load()? else {
            *self = Self::default();
            return Ok(());
        };
        let now = jiff::Timestamp::now().as_millisecond();
        let since = state.observing_since(now);
        let scope = state.scope();
        if scope == "off" || (!state.config.auto_start && since.is_none()) {
            *self = Self::default();
            return Ok(());
        }
        if scope != self.scope || self.auto_start != state.config.auto_start {
            *self = Self {
                scope: scope.to_owned(),
                auto_start: state.config.auto_start,
                ..Default::default()
            };
        }
        let poll = Instant::now();
        let refresh_hosts = self.since != since
            || self
                .last_full
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(60));
        self.since = since;
        let mut full = refresh_hosts;
        self.streams.retain(|host, stream| {
            let connected = stream.connected();
            if !connected {
                self.scanned_last_poll = false;
            }
            if !connected && !host.is_empty() {
                full = true;
                if since.is_none() {
                    // Idle auto-start has no timer snapshot to signal failure.
                    self.retries
                        .insert(host.clone(), Retry::failed(self.retries.get(host), poll));
                }
            } else if connected && since.is_none() {
                self.retries.remove(host);
            }
            connected
        });
        if refresh_hosts {
            self.hosts = if scope == "all" {
                // Keep the last known hosts on a transient discovery failure.
                remote::hosts().unwrap_or_else(|_| self.hosts.clone())
            } else {
                let (_, host) = remote::route(scope)?;
                BTreeSet::from([host.to_owned()])
            };
            self.streams
                .retain(|host, _| host.is_empty() || self.hosts.contains(host));
            self.retries.retain(|host, _| self.hosts.contains(host));
        }
        // A successful manual scan can recover before the next retry. Restore
        // its stream instead of replacing that newer reading with a gap.
        if let Some(timer) = state.timer.as_ref().filter(|t| t.active(now).is_some()) {
            let before = self.retries.len();
            self.retries
                .retain(|host, _| timer.agents.unavailable_hosts.contains(host));
            full |= self.retries.len() != before;
        }
        // A new subscription has no snapshot yet. Events remain live during
        // skipped polls, and a dropped connection always forces a fresh read.
        let local_connected = self.streams.contains_key("");
        if !local_connected
            && !scope.contains('@')
            && let Ok(stream) = Subscription::start(scope, "", self.auto_start)
        {
            self.streams.insert(String::new(), stream);
        }
        let (deferred, targets): (BTreeSet<_>, BTreeSet<_>) = self
            .hosts
            .iter()
            .filter(|host| !host.is_empty())
            .cloned()
            .partition(|host| self.retries.get(host).is_some_and(|retry| poll < retry.at));
        let retry_due = targets.iter().any(|host| self.retries.contains_key(host));
        full |= retry_due;
        if let Some(since) = since {
            // Avoid issuing a new SSH request for every remote pane every five
            // seconds. Reconcile at boundaries and periodically, and listen for
            // changes in between. A disconnected stream invalidates the cache.
            let reuse_remote = !full
                && scope == "all"
                && state.can_reuse_remote(now)
                && targets.iter().all(|host| self.streams.contains_key(host));
            let scanned = std::mem::take(&mut self.scanned_last_poll);
            if scanned && local_connected && reuse_remote && state.can_defer_scan(now) {
                return Ok(());
            }
            if reuse_remote {
                store::scan_state(&state, since, &BTreeSet::new(), &deferred, true)?;
            } else {
                let unavailable = store::scan_state(&state, since, &targets, &deferred, false)?;
                for host in &targets {
                    if unavailable.contains(host) {
                        let retry = Retry::failed(self.retries.get(host), Instant::now());
                        self.retries.insert(host.clone(), retry);
                    } else {
                        self.retries.remove(host);
                    }
                }
            }
            self.scanned_last_poll = true;
        }
        // Don't start events and a second discovery alongside the cold SSH
        // connection. Unreachable hosts stay unknown throughout the backoff.
        if full {
            for host in targets {
                if self.retries.get(&host).is_none_or(|retry| retry.at <= poll)
                    && !self.streams.contains_key(&host)
                    && let Ok(stream) = Subscription::start(scope, &host, self.auto_start)
                {
                    self.streams.insert(host, stream);
                }
            }
        }
        if refresh_hosts {
            self.last_full = Some(Instant::now());
        }
        Ok(())
    }
}

struct Subscription {
    child: Child,
}

impl Subscription {
    pub fn start(scope: &str, host: &str, auto_start: bool) -> Result<Self> {
        let mut cmd = command_on(host, "events");
        cmd.args(["events", "--json"]);
        if scope == "all" {
            cmd.arg("--all");
        } else {
            cmd.args(["-s", remote::route(scope)?.0]);
        }
        let mut child = cmd
            .stdout(Stdio::piped())
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let output = child
            .stdout
            .take()
            .context("Rex イベントを購読できません")?;
        let filter = scope.to_owned();
        let host = host.to_owned();
        thread::spawn(move || {
            let mut labels = BTreeMap::new();
            let mut panes = BTreeMap::new();
            let mut period = None;
            let mut launches = Launches::default();
            if auto_start && launches.on_connect(&filter, &host).is_err() {
                crate::diagnostics::record("rex_initial_scan_failed");
            }
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if !(line.contains("program_status_")
                    || auto_start && line.contains("process_changed"))
                {
                    continue;
                }
                let Ok(data) = serde_json::from_str(&line) else {
                    continue;
                };
                let Some((session, block)) = terminal(&data, &filter, &host) else {
                    continue;
                };
                let started = if auto_start
                    && let Some((origin, reported)) = launches.request(&session, block)
                {
                    match store::agent_launched(origin, reported) {
                        Ok(started) => started,
                        Err(_) => {
                            crate::diagnostics::record("focus_auto_start_failed");
                            None
                        }
                    }
                } else {
                    None
                };
                if block["name"] == "process_changed" {
                    continue;
                }
                let state = match store::load() {
                    Ok(Some(state)) => state,
                    Ok(None) => continue,
                    Err(_) => {
                        crate::diagnostics::record("state_load_failed");
                        continue;
                    }
                };
                if state.scope() != filter {
                    continue;
                }
                let now = jiff::Timestamp::now().as_millisecond();
                let Some(since) = state.observing_since(now) else {
                    continue;
                };
                if block["name"] == "program_status_removed" {
                    let Some(block_id) = block["block_id"].as_str() else {
                        continue;
                    };
                    if state.watched_panes().is_some_and(|known| {
                        !known.contains(&(session.clone(), block_id.to_owned()))
                    }) {
                        continue;
                    }
                    if let Some(ids) = block["payload"]["ids"].as_array() {
                        for id in ids.iter().filter_map(Value::as_str) {
                            let work = Working {
                                session_id: session.clone(),
                                block_id: block_id.into(),
                                app: String::new(),
                                title: String::new(),
                                record_id: super::activity::text(id),
                                at_ms: now,
                            };
                            if store::record_event(&state, since, Agents::default(), work).is_err()
                            {
                                crate::diagnostics::record("rex_end_failed");
                            }
                        }
                    }
                    continue;
                }
                if block["name"] != "program_status_changed" {
                    continue;
                }
                let Some((work, report)) =
                    status_event(&session, block, since, started == Some(since))
                else {
                    continue;
                };
                // Avoid querying labels and titles for replays. The transaction
                // checks this again against the latest state under the lock.
                if state.attention.stale_event(&work) {
                    continue;
                }
                if let Some(known) = state.watched_panes() {
                    // During the handoff, the targeted scan refreshes active records.
                    // Only an end event can change which ones we continue to watch.
                    if report.is_none()
                        || !known.contains(&(work.session_id.clone(), work.block_id.clone()))
                    {
                        continue;
                    }
                }
                if let Some(report) = report {
                    let mut sample = Agents::default();
                    sample.reports.push((work.clone(), report));
                    if store::record_event(&state, since, sample, work).is_err() {
                        crate::diagnostics::record("rex_end_failed");
                    }
                    continue;
                }
                if period != Some(since) {
                    labels.clear();
                    panes.clear();
                    period = Some(since);
                }
                if !labels.contains_key(&work.session_id)
                    && let Ok(list) = remote::list(&host)
                {
                    for s in list.sessions {
                        let label = super::activity::text(&s.label);
                        if !label.is_empty() {
                            labels.insert(s.session_id, label);
                        }
                    }
                }
                let mut sample = Agents {
                    observed: true,
                    ..Default::default()
                };
                if !panes.contains_key(&work.block_id)
                    && let Ok(blocks) = super::blocks(&work.session_id)
                {
                    for block in blocks {
                        let label = super::activity::text(&block.label);
                        if !label.is_empty() {
                            panes.insert(block.block_id, label);
                        }
                    }
                }
                if let Some(name) = panes.get(&work.block_id) {
                    sample.panes.insert(work.block_id.clone(), name.clone());
                }
                if let Some(label) = labels.get(&work.session_id) {
                    sample
                        .sessions
                        .insert(work.session_id.clone(), label.clone());
                }
                sample.working.insert(work.clone());
                if store::record_event(&state, since, sample, work).is_err() {
                    crate::diagnostics::record("rex_activity_failed");
                }
            }
        });
        Ok(Self { child })
    }

    pub fn connected(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Launches {
    fn request(&mut self, session: &str, block: &Value) -> Option<(Origin, Option<i64>)> {
        if !self.new_agent(block) {
            return None;
        }
        // A queued Working event may arrive after a manual stop. Apply the
        // same cutoff under the state lock as a report seen on reconnect.
        let (kind, reported) = if block["name"] == "process_changed" {
            (OriginKind::Launch, None)
        } else {
            let record: Record = serde_json::from_value(block["payload"]["record"].clone()).ok()?;
            (OriginKind::Working, record.reported_ms())
        };
        let origin = Origin {
            kind,
            session_id: session.to_owned(),
            block_id: block["block_id"].as_str()?.to_owned(),
            ..Origin::default()
        };
        Some((origin, reported))
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod scenarios;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Action, Mode, State};
    use serde_json::json;

    #[test]
    fn auto_start_when_an_existing_agent_begins_another_turn() {
        let mut launches = Launches::default();
        let mut state = State::default();
        state.config.auto_start = true;
        let mut event = json!({"block_id":"block:a","name":"program_status_changed",
            "payload":{"record":{"state":"working","app":"codex"}}});
        if launches.new_agent(&event) {
            state.start_for_agent("session:a", None, 1000).unwrap();
        }
        assert_eq!(state.timer.as_ref().map(|t| t.mode), Some(Mode::Focus));
        state.apply(Action::Stop { note: None }, 2000).unwrap();
        event["payload"]["record"]["progress"] = 50.into();
        assert!(!launches.new_agent(&event));
        for status in ["done", "idle", "error", "blocked"] {
            event["payload"]["record"]["state"] = status.into();
            assert!(!launches.new_agent(&event));
            event["payload"]["record"]["state"] = "working".into();
            assert!(launches.new_agent(&event));
        }
        let removed =
            json!({"block_id":"block:a","name":"program_status_removed","payload":{"ids":[""]}});
        assert!(!launches.new_agent(&removed));
        assert!(launches.new_agent(&event));
        event["payload"]["record"] = json!({"state":"working","app":"cargo"});
        assert!(!launches.new_agent(&event));
        event["payload"] =
            json!({"id":"child","record":{"state":"working","effective_app":"claude-code"}});
        assert!(launches.new_agent(&event));
        assert!(!launches.new_agent(&event));
    }

    #[test]
    fn auto_start_matches_the_agent_process_not_generic_activity_or_pid_replays() {
        let mut launches = Launches::default();
        let mut block = json!({"name":"process_changed","block_id":"block:a","payload":{"foreground":{"pid":21,"name":"zsh","cwd":"/projects/codex"}}});
        assert!(!launches.new_agent(&block));
        for (pid, process) in [
            (21, json!({"name":"codex"})),
            (22, json!({"name":"2.1.346","invoked_path":"/bin/claude"})),
            (23, json!({"name":"node","script":"/bin/gemini.js"})),
            (24, json!({"argv0":"/bin/opencode"})),
        ] {
            block["payload"]["foreground"] = process;
            block["payload"]["foreground"]["pid"] = pid.into();
            assert!(launches.new_agent(&block));
            assert!(!launches.new_agent(&block));
        }
        block["payload"]["foreground"] = json!({"pid":21,"name":"codex"});
        assert!(!launches.new_agent(&block));
        block["payload"]["foreground"] = json!({"pid":25,"name":"codex-helper"});
        assert!(!launches.new_agent(&block));
        block["payload"]["foreground"] = Value::Null;
        assert!(!launches.new_agent(&block));
    }

    #[test]
    fn auto_start_recovers_only_work_reported_after_the_last_stop() {
        let mut state = State::default();
        state.config.auto_start = true;
        state.apply(Action::Quick, 1000).unwrap();
        state.apply(Action::Stop { note: None }, 2000).unwrap();
        for at in [0, 1500, 2000] {
            assert!(!state.start_for_agent("session:a", Some(at), 3000).unwrap());
        }
        assert!(
            state
                .start_for_agent("session:a", Some(2500), 3000)
                .unwrap()
        );
        assert_eq!(state.timer.as_ref().unwrap().started_ms, 3000);
        assert_eq!(state.history.len(), 1);
    }

    #[test]
    fn initial_working_report_is_recorded_at_the_new_timer_boundary() {
        let block = json!({"name":"program_status_changed","block_id":"block:a",
            "payload":{"record":{"app":"codex","state":"working","updated_at":"2025-01-01T00:00:00Z"}}});
        let since = 1735689600003;
        assert!(status_event("session:a", &block, since, false).is_none());
        let (work, active) = status_event("session:a", &block, since, true).unwrap();
        assert!(active.is_none());
        assert_eq!(work.at_ms, since);
    }

    #[test]
    fn auto_start_only_applies_when_ready_in_the_configured_scope() {
        let mut state = State::default();
        assert!(!state.start_for_agent("session:a", None, 1000).unwrap());
        state.config.auto_start = true;
        state.config.focus_minutes = 17;
        state.config.scope = "off".into();
        assert!(!state.start_for_agent("session:a", None, 1000).unwrap());
        state.config.scope = "session:a@dev".into();
        assert!(!state.start_for_agent("session:a", None, 1001).unwrap());
        assert!(state.start_for_agent("session:a@dev", None, 1002).unwrap());
        assert!(!state.start_for_agent("session:a@dev", None, 1003).unwrap());
        let timer = state.timer.as_ref().unwrap();
        assert_eq!(
            (timer.mode, timer.started_ms, timer.limit_ms),
            (Mode::Focus, 1002, Some(1_020_000))
        );
        state.apply(Action::Pause, 2000).unwrap();
        assert!(!state.start_for_agent("session:a@dev", None, 3000).unwrap());
        assert!(state.timer.as_ref().unwrap().since_ms.is_none());
        state.apply(Action::Stop { note: None }, 4000).unwrap();
        state.config.scope = "all".into();
        for action in [
            Action::Start {
                task: None,
                flow: true,
                minutes: None,
            },
            Action::Review {
                task: None,
                minutes: None,
            },
            Action::Break {
                long: false,
                minutes: None,
            },
            Action::Break {
                long: true,
                minutes: None,
            },
        ] {
            state.apply(action, 5000).unwrap();
            let mode = state.timer.as_ref().unwrap().mode;
            assert!(!state.start_for_agent("session:a", None, 6000).unwrap());
            assert_eq!(state.timer.as_ref().unwrap().mode, mode);
            state.apply(Action::Stop { note: None }, 7000).unwrap();
        }
    }

    #[test]
    fn auto_start_filters_foreground_changes_by_server_and_session() {
        let event = json!({"type":"session_event","payload":{"session_id":"session:s","event":{
            "type":"block_event","payload":{"creator_name":"com.superlogical.terminal","name":"process_changed","block_id":"block:b"}}}});
        assert!(terminal(&event, "session:s", "dev").is_none());
        assert!(terminal(&event, "session:s@other", "dev").is_none());
        assert!(terminal(&event, "session:s@dev", "dev").is_some());
        assert_eq!(terminal(&event, "all", "dev").unwrap().0, "session:s@dev");
    }
    fn event(line: &str, scope: &str, since: i64) -> Option<(Working, Option<ReportState>)> {
        let data = serde_json::from_str(line).ok()?;
        let (session, block) = terminal(&data, scope, "")?;
        status_event(&session, block, since, false)
    }
    #[test]
    fn approval_events_close_on_resume_without_saving_message_bodies() {
        use crate::timer::Source;
        let mut s = State::default();
        s.apply(Action::Quick, 1000).unwrap();
        let mut event = |state: &str, now: i64| {
            let block = json!({"block_id":"block:a","name":"program_status_changed",
                "payload":{"id":"child","record":{"app":"codex","state":state,
                    "kind":"permission","msg":"not for storage","updated_at":format!("1970-01-01T00:00:0{}Z",now/1000)}}});
            let (work, signal) = status_event("session:a", &block, 1000, false).unwrap();
            let mut sample = Agents::default();
            if let Some(signal) = signal {
                sample.reports.push((work.clone(), signal));
            } else {
                sample.working.insert(work.clone());
            }
            assert!(s.observe(1000, sample, Source::Event(work), now));
        };
        event("working", 1000);
        event("blocked", 2000);
        event("blocked", 3000);
        event("working", 4000);
        s.apply(Action::Stop { note: None }, 5000).unwrap();
        let saved = serde_json::to_string(&s).unwrap();
        assert!(!saved.contains("not for storage"));
        let s: State = serde_json::from_str(&saved).unwrap();
        let e = &s.history[0];
        assert_eq!(e.agents.counts(), (1, Some(2)));
        assert_eq!(e.timeline.waits.len(), 1);
        let wait = &e.timeline.waits[0];
        assert_eq!(
            (wait.kind, wait.work.at_ms, wait.ended_ms, wait.resolved),
            (ReportState::Permission, 2000, Some(4000), true)
        );
    }

    #[test]
    fn short_working_transitions_are_scoped_and_do_not_store_messages() {
        let line = r#"{"type":"session_event","payload":{"session_id":"session:x","event":{"type":"block_event","payload":{"block_id":"block:a","creator_name":"com.superlogical.terminal","name":"program_status_changed","payload":{"id":"child","record":{"app":"other","state":"working","updated_at":"2025-01-01T00:00:00Z","msg":"private"}}}}}}"#;
        let (work, active) = event(line, "all", 0).unwrap();
        assert!(active.is_none());
        assert_eq!(work.record_id, "child");
        assert!(!serde_json::to_string(&work).unwrap().contains("private"));
        assert!(event(line, "session:y", 0).is_none());
        assert!(event(line, "all", work.at_ms + 1).is_none());
        assert_eq!(
            event(&line.replace("working", "idle"), "all", 0),
            Some((work, Some(ReportState::Unknown)))
        );
    }
}
