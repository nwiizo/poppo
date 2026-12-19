use std::{
    env,
    fs::{self, File},
    io::ErrorKind,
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
    scan_state(&state, since, &hosts, false)
}

pub(crate) fn scan_state(
    state: &State,
    since: i64,
    hosts: &std::collections::BTreeSet<String>,
    reuse_remote: bool,
) -> Result<()> {
    let start = Timestamp::now().as_millisecond();
    let scope = state.scope();
    let origin = state
        .timer
        .as_ref()
        .and_then(|timer| timer.timeline.origin.as_ref());
    let mut sample = crate::rex::observe(scope, since, state.watched_panes(), hosts, origin);
    capture_titles(state, &mut sample, since);
    if reuse_remote {
        state.include_remote(&mut sample, start);
    }
    record(scope, since, sample, Source::Snapshot(start))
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
    let state: State = serde_json::from_slice(&bytes).with_context(|| {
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
        serde_json::to_writer(&mut tmp, &state)?;
        tmp.as_file().sync_all()?;
        tmp.persist(path)?;
    }
    Ok(Snapshot {
        state,
        now,
        expired,
    })
}
