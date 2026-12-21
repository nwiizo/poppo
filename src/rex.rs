use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, env, path::Path, process::Command, time::Instant};
mod activity;
mod remote;
mod round;
pub use activity::observe;
pub use remote::valid_session;
pub use round::{Round, round_inbox};
#[cfg(target_os = "macos")]
mod stream;
pub(crate) use remote::hosts;
#[cfg(target_os = "macos")]
pub use stream::Monitor;

const BUNDLED: &str = "/Applications/Rex.app/Contents/Helpers/Rex Server.rex/Contents/MacOS/rex";

fn command_on(host: &str, operation: &str) -> Command {
    let bin = env::var_os("REX_BIN").unwrap_or_else(|| {
        if Path::new(BUNDLED).is_file() {
            BUNDLED.into()
        } else {
            "rex".into()
        }
    });
    let mut cmd = Command::new(bin);
    // Cold remote connections can take several seconds. A per-pane timeout
    // this long would multiply the delay for sessions with many panes.
    let timeout = match operation {
        "ls" | "events" if !host.is_empty() => "--timeout=8s",
        "session.select" => "--timeout=7s",
        _ => "--timeout=2s",
    };
    cmd.args(["--autostart=false", timeout]);
    if !host.is_empty() {
        cmd.args(["-S", host]);
    }
    cmd
}

fn run_on(host: &str, args: &[&str]) -> Result<Vec<u8>> {
    let started = Instant::now();
    let operation = args.first().context("Rex の操作が指定されていません")?;
    let output = command_on(host, operation)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .context("Rex CLI を起動できません。REX_BIN を確認してください")?;
    if !output.status.success() && !host.is_empty() {
        return Err(anyhow::anyhow!("Rex のリモート照会に失敗しました")
            .context(remote::Issue::from_output(&output, started.elapsed())));
    }
    ensure!(
        output.status.success(),
        "Rex に接続できないか、対象が終了しました。Rex でセッションを確認してください"
    );
    Ok(output.stdout)
}

fn query<T: DeserializeOwned>(args: &[&str]) -> Result<T> {
    query_on("", args)
}

fn query_on<T: DeserializeOwned>(host: &str, args: &[&str]) -> Result<T> {
    serde_json::from_slice(&run_on(host, args)?).context("Rex の応答を読み取れません")
}

#[derive(Deserialize, Serialize)]
pub struct Sessions {
    sessions: Vec<Session>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unavailable_hosts: Vec<String>,
    #[serde(skip_deserializing, skip_serializing_if = "BTreeMap::is_empty")]
    remote_issues: BTreeMap<String, remote::Issue>,
}
#[derive(Deserialize, Serialize)]
struct Session {
    session_id: String,
    #[serde(default)]
    label: String,
}

pub fn sessions() -> Result<Sessions> {
    remote::discover("all", &remote::hosts().unwrap_or_default())
}

#[derive(Deserialize)]
struct Blocks {
    blocks: Vec<Block>,
}

#[derive(Deserialize)]
struct Block {
    block_id: String,
    #[cfg(target_os = "macos")]
    #[serde(default)]
    window_id: String,
    creator_name: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    poppo_status: Option<Status>,
}

impl Block {
    fn terminal(&self) -> bool {
        self.creator_name == "com.superlogical.terminal" && valid_id(&self.block_id, "block:")
    }
}

#[derive(Clone, Deserialize)]
struct Status {
    #[serde(deserialize_with = "deserialize_records")]
    records: Vec<Record>,
}

// Rex's Lua bridge serializes an empty array as {}. Reject nonempty maps
// so a changed schema cannot silently mark active agents as idle.
fn deserialize_records<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Vec<Record>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Records {
        List(Vec<Record>),
        Empty {},
    }
    match Records::deserialize(input)? {
        Records::List(records) => Ok(records),
        Records::Empty {} => Ok(Vec::new()),
    }
}

#[derive(Clone, Deserialize)]
struct Record {
    #[serde(default)]
    id: String,
    updated_at: Option<String>,
    title: Option<String>,
    state: String,
    effective_app: Option<String>,
    app: Option<String>,
    kind: Option<String>,
}

#[derive(Serialize)]
pub struct Inbox {
    pub items: Vec<Item>,
    pub unavailable: usize,
}

#[derive(Serialize)]
pub struct Item {
    session_id: String,
    session_label: String,
    pub block_id: String,
    record_id: String,
    label: String,
    app: String,
    title: String,
    display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    recorded_name: Option<String>,
    state: String,
    kind: Option<String>,
    updated_ms: Option<i64>,
}

pub fn valid_id(id: &str, prefix: &str) -> bool {
    id.strip_prefix(prefix)
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

fn blocks(session: &str) -> Result<Vec<Block>> {
    ensure!(
        valid_session(session) || valid_id(session, "block:"),
        "Rex の完全なセッション ID を指定してください"
    );
    let (session, host) = remote::route(session)?;
    let result: Blocks = query_on(host, &["block", "ls", "-s", session, "--json"])?;
    Ok(result.blocks.into_iter().filter(Block::terminal).collect())
}

fn scan_blocks(session: &Session) -> Result<Vec<Block>> {
    const SNAPSHOT: &str = include_str!("rex/session_status.lua");
    let id = &session.session_id;
    let (session, host) = remote::route(id)?;
    if valid_id(session, "session:")
        && let Ok(mut batch) =
            query_on::<Blocks>(host, &["do", "-s", session, "-e", SNAPSHOT, "--json"])
    {
        batch.blocks.retain(Block::terminal);
        if batch.blocks.iter().all(|pane| pane.poppo_status.is_some()) {
            return Ok(batch.blocks);
        }
    }
    // Older Rex versions and pane-scoped requests use the
    // existing bounded queries, preserving partial results on failures.
    blocks(id)
}

fn pending(state: &str) -> bool {
    matches!(state, "blocked" | "error")
}

fn visible(state: &str) -> bool {
    pending(state) || matches!(state, "done" | "working")
}

impl Inbox {
    fn collect(&mut self, session: &Session, block: Block, status: Status) {
        for record in status.records.into_iter().filter(|r| visible(&r.state)) {
            self.items.push(Item {
                session_id: session.session_id.clone(),
                session_label: activity::text(&session.label),
                label: activity::text(&block.label),
                block_id: block.block_id.clone(),
                record_id: activity::text(&record.id),
                updated_ms: record.reported_ms(),
                title: activity::text(record.title.as_deref().unwrap_or_default()),
                display_name: record.name(),
                recorded_name: None,
                app: record
                    .effective_app
                    .or(record.app)
                    .unwrap_or_else(|| "Terminal".into()),
                state: record.state,
                kind: record.kind,
            });
        }
    }

    fn order(&mut self) {
        // Rex reports the last update, not the time a user started waiting.
        self.items.sort_by_key(|item| match item.state.as_str() {
            "done" => (
                1,
                item.updated_ms.map(i64::saturating_neg).unwrap_or(i64::MAX),
            ),
            "working" => (2, 0),
            "blocked" | "error" => (0, item.updated_ms.unwrap_or(i64::MAX)),
            _ => (3, 0),
        });
    }

    pub fn retain_pending(&mut self) {
        self.items.retain(|item| pending(&item.state));
    }
}

fn terminal_method<T: DeserializeOwned>(session: &str, block: &str, method: &str) -> Result<T> {
    let (session, host) = remote::route(session)?;
    query_on(
        host,
        &["block", "call", "-s", session, "-b", block, method, "{}"],
    )
}

fn status(session: &str, block: &str) -> Result<Status> {
    terminal_method(session, block, "program_status")
}

pub fn terminal_title(session: &str, block: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct TerminalTitle {
        title: String,
    }
    let result: TerminalTitle = terminal_method(session, block, "title").ok()?;
    // Some TUIs prefix their title with a rotating Braille spinner.
    let name = activity::text(
        result
            .title
            .trim_start_matches(|c: char| matches!(c, '\u{2800}'..='\u{28ff}')),
    );
    (!name.is_empty()).then_some(name)
}

// Each query starts a Rex CLI process. Bound the fan-out even with many
// sessions, and collect in input order so ties never jump around on refresh.
fn read_batch<T: Sync, U: Send>(
    items: &[T],
    read: impl Fn(&T) -> Result<U> + Sync,
) -> Vec<Result<U>> {
    let mut results = Vec::with_capacity(items.len());
    for group in items.chunks(4) {
        std::thread::scope(|scope| {
            let jobs = group
                .iter()
                .map(|item| scope.spawn(|| read(item)))
                .collect::<Vec<_>>();
            for job in jobs {
                results.push(
                    job.join()
                        .unwrap_or_else(|_| Err(anyhow::anyhow!("Rex の照会が中断されました"))),
                );
            }
        });
    }
    results
}

fn inbox_status((session, block): &(&Session, Block)) -> Result<Status> {
    let mut snapshot = match &block.poppo_status {
        Some(snapshot) => snapshot.clone(),
        None => status(&session.session_id, &block.block_id)?,
    };
    if matches!(block.label.trim(), "" | "shell") {
        let mut fallback = None;
        for record in &mut snapshot.records {
            if visible(&record.state) && record.title.as_deref().is_none_or(|t| t.trim().is_empty())
            {
                record.title = fallback
                    .get_or_insert_with(|| terminal_title(&session.session_id, &block.block_id))
                    .clone();
            }
        }
    }
    Ok(snapshot)
}

pub fn inbox(session: &str) -> Result<Inbox> {
    let mut result = Inbox {
        items: Vec::new(),
        unavailable: 0,
    };
    let sessions = if session == "all" {
        let list = sessions()?;
        result.unavailable = list.unavailable_hosts.len();
        list.sessions
    } else {
        vec![Session {
            session_id: session.to_owned(),
            label: String::new(),
        }]
    };
    let mut targets = Vec::new();
    let lists = read_batch(&sessions, scan_blocks);
    for (s, list) in sessions.iter().zip(lists) {
        match list {
            Ok(panes) => targets.extend(panes.into_iter().map(|pane| (s, pane))),
            Err(_) if session == "all" => {
                result.unavailable += 1;
            }
            Err(e) => return Err(e),
        };
    }
    let reports = read_batch(&targets, inbox_status);
    for ((s, block), report) in targets.into_iter().zip(reports) {
        match report {
            Ok(status) => result.collect(s, block, status),
            Err(_) => result.unavailable += 1,
        }
    }
    result.order();
    Ok(result)
}

fn focus_block(session: &str, block: &str) -> Result<Block> {
    let pane = blocks(session)?
        .into_iter()
        .find(|b| b.block_id == block)
        .context("ペインが移動または終了しました。一覧を更新してください")?;
    let (session, host) = remote::route(session)?;
    run_on(host, &["focus", "-s", session, block])?;
    Ok(pane)
}

pub fn focus(session: &str, block: &str) -> Result<()> {
    focus_block(session, block).map(drop)
}

#[cfg(target_os = "macos")]
fn mac_client_named<'a>(list: &'a serde_json::Value, label: Option<&str>) -> Result<&'a str> {
    let mut local = list["clients"]
        .as_array()
        .context("Rex の接続先を取得できません")?
        .iter()
        .filter(|c| {
            c["connection_state"] == "connected"
                && match label {
                    None => c["principal"]["transport"] == "unix",
                    Some(name) => c["info"]["label"] == name,
                }
                && c["info"]["kind"] == "app"
                && c["info"]["platform"] == "macos"
        })
        .filter_map(|c| c["client_id"].as_str())
        .filter(|id| valid_id(id, "client:"));
    let id = local.next().context("この Mac で Rex を開いてください")?;
    ensure!(
        local.next().is_none(),
        "この Mac で複数の Rex が起動しています"
    );
    Ok(id)
}

#[cfg(target_os = "macos")]
fn mac_client(list: &serde_json::Value) -> Result<&str> {
    mac_client_named(list, None)
}

// Server focus selects a block inside a session. Rex.app also needs to
// display that session and window, even if another session is visible.
#[cfg(target_os = "macos")]
pub fn show_pane(session: &str, block: &str) -> Result<()> {
    ensure!(valid_session(session), "Rex のセッションが見つかりません");
    let list = query(&["client", "ls", "--json"])?;
    let local = mac_client(&list)?;
    let (id, host) = remote::route(session)?;
    let remote_clients;
    let client = if host.is_empty() {
        local
    } else {
        // Each server assigns a different client ID. Never select an
        // arbitrary Mac on the remote server (it may be the host's own UI).
        let label = list["clients"]
            .as_array()
            .and_then(|clients| {
                clients.iter().find(|c| c["client_id"] == local)?["info"]["label"].as_str()
            })
            .filter(|name| !name.is_empty())
            .context("この Mac の Rex を識別できません")?;
        remote_clients = query_on(host, &["client", "ls", "--json"])?;
        mac_client_named(&remote_clients, Some(label))?
    };
    let pane = focus_block(session, block)?;
    let mut select = command_on(host, "session.select");
    select
        .args(["-C", client, "do", "session.select"])
        .arg(format!("session_id={id}"));
    if valid_id(&pane.window_id, "window:") {
        select.arg(format!("window_id={}", pane.window_id));
    }
    let output = select.output()?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("Rex でセッションを開けません。{}", reason.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn jump_selects_only_a_single_connected_local_rex_app() {
        let app = serde_json::json!({"info":{"kind":"app","platform":"macos"},
            "connection_state":"connected","principal":{"transport":"unix"},"client_id":"client:mac"});
        let mut remote = app.clone();
        remote["principal"]["transport"] = "tcp".into();
        let mut cli = app.clone();
        cli["info"]["kind"] = "cli".into();
        let mut offline = app.clone();
        offline["connection_state"] = "disconnected".into();
        let mut list = serde_json::json!({"clients":[remote,cli,offline]});
        assert!(mac_client(&list).is_err());
        list["clients"].as_array_mut().unwrap().push(app.clone());
        assert_eq!(mac_client(&list).unwrap(), "client:mac");
        list["clients"].as_array_mut().unwrap().push(app);
        assert!(mac_client(&list).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn remote_jump_requires_exactly_one_matching_mac() {
        let client = serde_json::json!({"info":{"kind":"app","platform":"macos","label":"my Mac"},
            "connection_state":"connected","principal":{"transport":"unix"},"client_id":"client:remote"});
        let mut list = serde_json::json!({"clients":[client.clone(),client.clone()]});
        assert!(mac_client_named(&list, Some("my Mac")).is_err());
        list["clients"][0]["info"]["label"] = "host".into();
        list["clients"][0]["client_id"] = "client:host".into();
        assert_eq!(
            mac_client_named(&list, Some("my Mac")).unwrap(),
            "client:remote"
        );
        assert!(mac_client_named(&list, Some("other")).is_err());
    }

    #[test]
    fn inbox_prioritizes_old_requests_and_keeps_their_work_titles() {
        let mut inbox = Inbox {
            items: vec![],
            unavailable: 1,
        };
        let session = Session {
            session_id: "session:work".into(),
            label: "Work".into(),
        };
        let pane: Block = serde_json::from_str(
            r#"{"block_id":"block:a","creator_name":"com.superlogical.terminal","label":"shell"}"#,
        )
        .unwrap();
        let records=serde_json::from_str(r#"{"records":[
            {"id":"missing","app":"codex","state":"blocked"},
            {"id":"working","app":"codex","state":"working"},
            {"id":"question","state":"blocked","title":"質問","updated_at":"2026-01-01T10:02:00Z"},
            {"id":"older","state":"done","updated_at":"2026-01-01T10:00:00Z"},
            {"id":"latest","state":"done","updated_at":"2026-01-01T10:04:00Z"},
            {"id":"failure","state":"error","title":"  ビルドの修正  ","msg":"secret","updated_at":"2026-01-01T10:01:00Z"}
        ]}"#).unwrap();
        inbox.collect(&session, pane, records);
        inbox.order();
        let report = serde_json::to_value(&inbox).unwrap();
        let ids = inbox
            .items
            .iter()
            .map(|i| i.record_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
            [
                "failure", "question", "missing", "latest", "older", "working"
            ]
        );
        assert_eq!(report["items"][0]["title"], "ビルドの修正");
        assert!(!report.to_string().contains("secret"));
        inbox.retain_pending();
        assert_eq!(inbox.items.len(), 3);
        assert_eq!(inbox.unavailable, 1);
    }

    #[test]
    fn child_question_wins_over_running_parent() {
        let block = Block {
            poppo_status: None,
            block_id: "block:a".into(),
            #[cfg(target_os = "macos")]
            window_id: String::new(),
            label: "api".into(),
            creator_name: "com.superlogical.terminal".into(),
        };
        let status = serde_json::from_str(r#"{"records":[{"app":"claude","state":"working"},{"effective_app":"claude","state":"blocked","kind":"question","msg":"secret"}]}"#).unwrap();
        let mut inbox = Inbox {
            items: Vec::new(),
            unavailable: 0,
        };
        inbox.collect(
            &Session {
                session_id: "session:x".into(),
                label: "App".into(),
            },
            block,
            status,
        );
        inbox.order();
        assert_eq!(inbox.items.len(), 2);
        assert_eq!(inbox.items[0].state, "blocked");
        assert_eq!(inbox.items[0].app, "claude");
        assert_eq!(inbox.items[0].display_name, "Claude Code");
        assert_eq!(inbox.items[0].session_id, "session:x");
        assert!(!serde_json::to_string(&inbox).unwrap().contains("secret"));
    }

    #[test]
    fn rejects_unscoped_targets_and_flags() {
        for id in [
            "",
            "-A",
            "session:",
            "session:a b",
            "block:abc\n",
            "server:foo",
        ] {
            assert!(blocks(id).is_err());
        }
    }
}
