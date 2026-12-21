use super::{Sessions, query, read_batch, valid_id};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fmt, process::Output, time::Duration};

// Rex stderr can contain SSH endpoints, user names and local paths. Only
// report known categories. Never use these heuristics to authorize a retry.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Issue {
    reason: &'static str,
    exit_code: Option<i32>,
    elapsed_ms: u128,
}

impl Issue {
    pub(super) fn from_output(output: &Output, elapsed: Duration) -> Self {
        let message = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
        let reason =
            if message.contains("no route to host") || message.contains("network is unreachable") {
                "network_unreachable"
            } else if message.contains("operation not permitted")
                || message.contains("permission denied")
            {
                "access_denied"
            } else if message.contains("timed out") || message.contains("deadline exceeded") {
                "timeout"
            } else if message.contains("no rex server is running") {
                "server_not_running"
            } else if message.contains("connection refused") {
                "connection_refused"
            } else if message.contains("host key verification failed") {
                "host_key_verification_failed"
            } else {
                "remote_error"
            };
        Self {
            reason,
            exit_code: output.status.code(),
            elapsed_ms: elapsed.as_millis(),
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Rex: {} ({} ms)", self.reason, self.elapsed_ms)
    }
}

// Local IDs keep their original spelling. The suffix selects a configured
// Rex host, never a free-form endpoint supplied by a history entry.
fn label(name: &str) -> bool {
    name.starts_with(char::is_alphanumeric)
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub(super) fn route(id: &str) -> Result<(&str, &str)> {
    let (session, host) = match id.split_once('@') {
        Some((session, host)) => {
            ensure!(label(host), "Rex のホスト名が無効です");
            (session, host)
        }
        None => (id, ""),
    };
    ensure!(
        valid_id(session, "session:") || valid_id(session, "block:"),
        "Rex の ID が無効です"
    );
    Ok((session, host))
}

pub fn valid_session(id: &str) -> bool {
    id.starts_with("session:") && route(id).is_ok()
}

pub(super) fn qualify(id: &str, host: &str) -> String {
    if host.is_empty() {
        id.to_owned()
    } else {
        format!("{id}@{host}")
    }
}

pub(crate) fn hosts() -> Result<BTreeSet<String>> {
    #[derive(Deserialize)]
    struct List {
        hosts: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        host: Host,
    }
    #[derive(Deserialize)]
    struct Host {
        label: String,
        #[serde(default)]
        endpoints: Vec<String>,
        host_id: Option<String>,
    }
    let mut list: List = query(&["hosts", "--json"])?;
    list.hosts.sort_by(|a, b| a.host.label.cmp(&b.host.label));
    let mut ids = BTreeSet::new();
    let mut endpoints = BTreeSet::new();
    let mut labels = BTreeSet::new();
    for entry in list.hosts {
        let host = entry.host;
        if label(&host.label)
            && host
                .host_id
                .is_none_or(|id| id.is_empty() || ids.insert(id))
            && (host.endpoints.is_empty() || endpoints.insert(host.endpoints))
        {
            labels.insert(host.label);
        }
    }
    Ok(labels)
}

pub(super) fn list(host: &str) -> Result<Sessions> {
    let mut list: Sessions = super::query_on(host, &["ls", "--json"])?;
    list.sessions
        .retain(|s| valid_id(&s.session_id, "session:"));
    if !host.is_empty() {
        for s in &mut list.sessions {
            s.session_id = qualify(&s.session_id, host);
            s.label = format!("{host} · {}", s.label);
        }
    }
    Ok(list)
}

pub(super) fn discover(scope: &str, hosts: &BTreeSet<String>) -> Result<Sessions> {
    if scope != "all" {
        let (_, host) = route(scope)?;
        let mut sessions = list(host)?;
        sessions.sessions.retain(|s| s.session_id == scope);
        return Ok(sessions);
    }
    let targets: Vec<_> = hosts.iter().collect();
    let mut result = list("")?;
    let mut known: BTreeSet<_> = result
        .sessions
        .iter()
        .map(|s| s.session_id.clone())
        .collect();
    for (name, response) in targets.iter().zip(read_batch(&targets, |host| list(host))) {
        match response {
            Ok(remote) => {
                for session in remote.sessions {
                    // Two labels may connect to the same Rex server.
                    let (id, _) = route(&session.session_id)?;
                    if known.insert(id.to_owned()) {
                        result.sessions.push(session);
                    }
                }
            }
            Err(error) => {
                if let Some(issue) = error.downcast_ref::<Issue>() {
                    result.remote_issues.insert(name.to_string(), issue.clone());
                }
                result.unavailable_hosts.push(name.to_string());
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_session_routes_only_to_named_hosts() {
        assert_eq!(
            route("session:a@dev-box").unwrap(),
            ("session:a", "dev-box")
        );
        assert_eq!(route("session:a").unwrap(), ("session:a", ""));
        for invalid in [
            "@local",
            "session:a@",
            "session:a@ssh://dev",
            "session:a@dev:443",
            "session:a@-S",
            "session:a@a@b",
            "session:a@/tmp/socket",
            "block:a@dev",
        ] {
            assert!(!valid_session(invalid));
        }
    }
}
