use super::{Inbox, Item, Status, activity::text, read_batch, status, valid_id, visible};
use crate::{
    store,
    timer::{Agents, Mode, State, Working},
};
use anyhow::{Context, Result, ensure};
use jiff::Timestamp;
use serde::Serialize;
use std::collections::BTreeMap;

pub enum Round {
    Current,
    Last,
    Started(i64),
}

#[derive(Serialize)]
pub struct RoundInbox {
    started_ms: i64,
    mode: Mode,
    checked_ms: i64,
    unreported: usize,
    #[serde(flatten)]
    pub inbox: Inbox,
}

impl Round {
    fn find(self, state: &State) -> Result<(i64, Mode, &Agents)> {
        let focus = |mode| matches!(mode, Mode::Focus | Mode::Flow);
        if let Some(t) = state.timer.as_ref()
            && focus(t.mode)
            && (matches!(self, Self::Current)
                || matches!(self, Self::Started(id) if id == t.started_ms))
        {
            return Ok((t.started_ms, t.mode, &t.agents));
        }
        let entry = state
            .history
            .iter()
            .rev()
            .find(|entry| {
                focus(entry.mode)
                    && match self {
                        Self::Current => false,
                        Self::Last => true,
                        Self::Started(id) => entry.start() == id,
                    }
            })
            .context("該当する集中・Flow の計測がありません")?;
        Ok((entry.start(), entry.mode, &entry.agents))
    }
}

// This is a point-in-time comparison. Never merge a later report back into
// the saved intervals, or query other terminals to fill a missing record.
pub fn round_inbox(round: Round) -> Result<RoundInbox> {
    let state = store::load()?.context("計測の記録がありません")?;
    let (started_ms, mode, agents) = round.find(&state)?;
    let scope = state.scope();
    ensure!(scope != "off", "Rex の記録がオフです");
    let inbox = inspect(agents, scope, status);
    let unreported = inbox
        .items
        .iter()
        .filter(|i| i.state == "unreported")
        .count();
    Ok(RoundInbox {
        started_ms,
        mode,
        checked_ms: Timestamp::now().as_millisecond(),
        unreported,
        inbox,
    })
}

fn inspect(
    agents: &Agents,
    scope: &str,
    read: impl Fn(&str, &str) -> Result<Status> + Sync,
) -> Inbox {
    // A single pane can host a parent and multiple children. A record can
    // start working several times. Query each pane once and show each identity once.
    let mut panes = BTreeMap::new();
    for w in &agents.working {
        if scope == "all" || scope == w.session_id {
            panes
                .entry((&w.session_id, &w.block_id))
                .or_insert_with(BTreeMap::new)
                .insert((&w.record_id, &w.app), w);
        }
    }
    let targets: Vec<_> = panes.into_iter().collect();
    let responses = read_batch(&targets, |((session, block), _)| {
        ensure!(
            super::valid_session(session) && valid_id(block, "block:"),
            "無効な Rex ペインです"
        );
        read(session, block)
    });
    let mut inbox = Inbox {
        items: Vec::new(),
        unavailable: 0,
    };
    for ((_, records), response) in targets.into_iter().zip(responses) {
        for w in records.into_values() {
            let item = compare(agents, w, response.as_ref().ok());
            if response.is_err() {
                inbox.unavailable += 1;
            }
            inbox.items.push(item);
        }
    }
    inbox.order();
    inbox
}

fn compare(agents: &Agents, w: &Working, status: Option<&Status>) -> Item {
    let report = status.and_then(|s| {
        s.records
            .iter()
            .find(|r| visible(&r.state) && text(&r.id) == w.record_id && r.name() == w.app)
    });
    let missing = if status.is_none() {
        "unavailable"
    } else {
        "unreported"
    };
    Item {
        session_id: w.session_id.clone(),
        session_label: agents
            .sessions
            .get(&w.session_id)
            .cloned()
            .unwrap_or_default(),
        block_id: w.block_id.clone(),
        record_id: w.record_id.clone(),
        label: agents.panes.get(&w.block_id).cloned().unwrap_or_default(),
        app: w.app.clone(),
        display_name: w.app.clone(),
        recorded_name: agents.work_name(w).cloned(),
        title: report
            .and_then(|r| r.title.as_deref())
            .map(text)
            .unwrap_or_default(),
        state: report.map_or(missing, |r| &r.state).to_owned(),
        kind: report.and_then(|r| r.kind.clone()),
        updated_ms: report.and_then(|r| r.reported_ms()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn only_matching_panes_apps_and_child_records_are_current() {
        let work = |session: &str, id: &str, at_ms| Working {
            at_ms,
            session_id: session.into(),
            block_id: "block:one".into(),
            app: "Codex".into(),
            record_id: id.into(),
            title: "設計".into(),
        };
        let mut a = Agents::default();
        for id in ["", "child", "other-app", "gone"] {
            a.working.insert(work("session:a", id, 1000));
        }
        a.working.insert(work("session:a", "child", 2000));
        a.working.insert(work("session:b", "child", 2000));
        let calls = AtomicUsize::new(0);
        let inbox = inspect(&a, "session:a", |s, b| {
            assert_eq!((s, b), ("session:a", "block:one"));
            calls.fetch_add(1, Ordering::Relaxed);
            Ok(serde_json::from_str(
                r#"{"records":[
                {"state":"done","app":"codex"},
                {"state":"blocked","id":"child","effective_app":"codex-cli","kind":"permission","title":"確認","msg":"secret"},
                {"state":"error","id":"other-app","app":"claude"},
                {"state":"working","id":"other-child","app":"codex"}
            ]}"#,
            )?)
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        assert_eq!(inbox.unavailable, 0);
        assert_eq!(
            inbox
                .items
                .iter()
                .map(|r| r.state.as_str())
                .collect::<Vec<_>>(),
            ["blocked", "done", "unreported", "unreported"]
        );
        assert_eq!(inbox.items[0].recorded_name.as_deref(), Some("設計"));
        assert_eq!(inbox.items[0].title, "確認");
        assert!(!serde_json::to_string(&inbox).unwrap().contains("secret"));
    }
}
