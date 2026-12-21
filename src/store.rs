use std::{
    env,
    fs::{self, File},
    io::{BufWriter, ErrorKind, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use jiff::Timestamp;
use tempfile::NamedTempFile;

use crate::timer::{Action, Agents, Source, State};

#[cfg(target_os = "macos")]
mod menu;
#[cfg(target_os = "macos")]
pub use menu::MenuReader;

pub struct Snapshot {
    pub state: State,
    pub now: i64,
    pub expired: bool,
}

fn data_dir() -> Result<PathBuf> {
    if let Some(dir) = env::var_os("POPPO_HOME").filter(|d| !d.is_empty()) {
        return Ok(dir.into());
    }
    let home = env::var_os("HOME")
        .filter(|d| !d.is_empty())
        .context("HOME または POPPO_HOME を指定してください")?;
    let base = if cfg!(target_os = "macos") {
        "Library/Application Support/Poppo"
    } else {
        ".local/state/poppo"
    };
    Ok(PathBuf::from(home).join(base))
}

pub fn update(action: Option<Action>) -> Result<Snapshot> {
    update_in(&data_dir()?, action)
}

fn update_in(dir: &Path, action: Option<Action>) -> Result<Snapshot> {
    transaction_in(dir, |state, now| {
        let expired = state.expire(now)?;
        let changed = action.is_some();
        if let Some(action) = action {
            state.apply(action, now)?;
        }
        Ok((expired, changed))
    })
}

// Query Rex without holding the data lock. Ignore replies from a stopped or
// paused interval, even if a second interval has the same task name.
pub fn scan() -> Result<()> {
    let Some(state) = load()? else { return Ok(()) };
    let scope = state.scope();
    let start = Timestamp::now().as_millisecond();
    let Some(since) = state.observing_since(start) else {
        return Ok(());
    };
    let hosts = if scope == "all" {
        crate::rex::hosts().unwrap_or_default()
    } else {
        Default::default()
    };
    scan_state(&state, since, &hosts, &Default::default(), false).map(drop)
}

pub(crate) fn scan_state(
    state: &State,
    since: i64,
    hosts: &std::collections::BTreeSet<String>,
    deferred: &std::collections::BTreeSet<String>,
    reuse_remote: bool,
) -> Result<Vec<String>> {
    let start = Timestamp::now().as_millisecond();
    let scope = state.scope();
    let origin = state
        .timer
        .as_ref()
        .and_then(|timer| timer.timeline.origin.as_ref());
    let mut sample =
        crate::rex::observe(scope, since, state.watched_panes(), hosts, deferred, origin);
    capture_titles(state, &mut sample, since);
    if reuse_remote {
        state.include_remote(&mut sample, start);
    }
    let unavailable = sample.unavailable_hosts.clone();
    record(scope, since, sample, Source::Snapshot(start))?;
    Ok(unavailable)
}

// A pane label ("shell" by default) and the title set by its program are
// separate Rex properties. Read the latter once per pane, outside the lock.
fn capture_titles(state: &State, sample: &mut Agents, since: i64) {
    let Some(timer) = state
        .timer
        .as_ref()
        .filter(|t| t.tracking_since(Timestamp::now().as_millisecond()) == Some(since))
    else {
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    for w in &sample.working {
        if !timer.agents.titles.contains_key(&w.block_id)
            && seen.insert(&w.block_id)
            && let Some(title) = crate::rex::terminal_title(&w.session_id, &w.block_id)
        {
            sample.titles.insert(w.block_id.clone(), title);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn agent_launched(origin: crate::timer::Origin, reported: Option<i64>) -> Result<Option<i64>> {
    agent_launched_in(&data_dir()?, origin, reported)
}

#[cfg(target_os = "macos")]
fn agent_launched_in(
    dir: &Path,
    origin: crate::timer::Origin,
    reported: Option<i64>,
) -> Result<Option<i64>> {
    // Recheck preferences and timer together under the CLI's lock. A launch
    // must never toggle or replace a timer started by a competing action.
    let mut started = None;
    transaction_in(dir, |state, now| {
        // A Rex event can arrive between the deadline and the next menu poll.
        // Persist the transition even when the event itself is rejected.
        let expired = state.expire(now)?;
        let changed = state.start_for_agent(&origin.session_id, reported, now)?;
        if changed && let Some(timer) = &mut state.timer {
            timer.timeline.origin = Some(origin);
        }
        started = changed.then_some(now);
        Ok((expired, changed))
    })?;
    Ok(started)
}

#[cfg(all(test, target_os = "macos"))]
mod launch_tests;

#[cfg(target_os = "macos")]
pub fn record_event(
    state: &State,
    since: i64,
    mut sample: Agents,
    work: crate::timer::Working,
) -> Result<()> {
    if !sample.working.is_empty() {
        capture_titles(state, &mut sample, since);
    }
    record(state.scope(), since, sample, Source::Event(work))
}

fn record(scope: &str, since: i64, sample: Agents, source: Source) -> Result<()> {
    transaction(|current, now| {
        if current.scope() != scope {
            return Ok((false, false));
        }
        Ok((false, current.try_observe(since, sample, source, now)?))
    })?;
    Ok(())
}

pub(crate) fn load() -> Result<Option<State>> {
    load_file(&data_dir()?.join("state.json"))
}

fn load_file(path: &Path) -> Result<Option<State>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| path.display().to_string()),
    };
    let mut state: State = serde_json::from_slice(&bytes).with_context(|| {
        format!(
            "{} を読み取れません。元のファイルは保持しました",
            path.display()
        )
    })?;
    state.config.validate().with_context(|| {
        format!(
            "{} の設定が不正です。元のファイルは保持しました",
            path.display()
        )
    })?;
    // Older clients expect this key in saved settings. Normalize it only
    // after validation so invalid files still fail without being overwritten.
    state.config.break_volume = 0;
    Ok(Some(state))
}

fn transaction(change: impl FnOnce(&mut State, i64) -> Result<(bool, bool)>) -> Result<Snapshot> {
    transaction_in(&data_dir()?, change)
}

fn transaction_in(
    dir: &Path,
    change: impl FnOnce(&mut State, i64) -> Result<(bool, bool)>,
) -> Result<Snapshot> {
    fs::create_dir_all(dir).with_context(|| format!("{} を作成できません", dir.display()))?;
    // Lock a separate file because persist replaces the state inode.
    let lock = File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(dir.join("poppo.lock"))?;
    lock.lock()?;
    let path = dir.join("state.json");
    let mut state = load_file(&path)?.unwrap_or_default();
    let migrated = state.migrate_free_task();
    let now = Timestamp::now().as_millisecond();
    let (expired, changed) = change(&mut state, now)?;
    if expired || changed || migrated {
        let mut tmp = NamedTempFile::new_in(dir)?;
        write_state(&mut tmp, &state)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
    }
    Ok(Snapshot {
        state,
        now,
        expired,
    })
}

fn write_state(out: impl Write, state: &State) -> Result<()> {
    // Keep memory bounded as history grows. Propagate flush failures before
    // syncing and atomically replacing the last good file.
    let mut writer = BufWriter::with_capacity(64 * 1024, out);
    serde_json::to_writer(&mut writer, state)?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Sink {
        data: Vec<u8>,
        writes: usize,
        fail_flush: bool,
    }

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.writes += 1;
            self.data.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            if self.fail_flush {
                return Err(std::io::Error::other("flush failed"));
            }
            Ok(())
        }
    }

    #[test]
    fn save_batches_history_without_changing_the_file_format() {
        let mut state = State::default();
        for i in 1..=500 {
            state.apply(Action::Quick, i * 2000).unwrap();
            state
                .apply(Action::Stop { note: None }, i * 2000 + 1000)
                .unwrap();
        }
        let mut out = Sink::default();
        write_state(&mut out, &state).unwrap();
        assert_eq!(state.history.len(), 500);
        assert_eq!(out.data, serde_json::to_vec(&state).unwrap());
        assert!(
            out.writes <= out.data.len().div_ceil(4096),
            "{} writes",
            out.writes
        );
    }

    #[test]
    fn flush_errors_prevent_publishing_a_partial_save() {
        let out = Sink {
            fail_flush: true,
            ..Sink::default()
        };
        assert!(write_state(out, &State::default()).is_err());
    }
}
