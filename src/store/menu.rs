//! Read-only reuse for the menu bar. Writers and deadline transitions always
//! read the current file under the same lock as the CLI and Rex.
use std::{fs, io::ErrorKind, os::unix::fs::MetadataExt, path::PathBuf};

use anyhow::{Context, Result};
use jiff::Timestamp;

use super::{Snapshot, data_dir, update_in};

pub struct MenuReader {
    directory: PathBuf,
    cached: Option<(Option<fs::Metadata>, Snapshot)>,
}

pub struct MenuUpdate<'a> {
    pub snapshot: &'a Snapshot,
    changed: bool,
}

impl MenuUpdate<'_> {
    pub fn needs_panel(&self, visible: bool) -> bool {
        // Even while hidden, the panel prepares the next right-click action
        // when a CLI command changes the selection or ends a timer.
        visible || (self.changed && self.snapshot.state.timer.is_none())
    }
}

impl MenuReader {
    pub fn new() -> Result<Self> {
        Ok(Self {
            directory: data_dir()?,
            cached: None,
        })
    }

    pub fn poll(&mut self) -> Result<MenuUpdate<'_>> {
        self.update(None)
    }

    // History navigation uses the exact snapshot shown in the panel. Never
    // wait for a concurrent writer or expire a timer to browse a past day.
    pub fn displayed(&self) -> Result<&super::State> {
        self.cached
            .as_ref()
            .map(|(_, s)| &s.state)
            .context("記録を読み込めません")
    }

    pub fn update(&mut self, action: Option<super::Action>) -> Result<MenuUpdate<'_>> {
        let file = self.directory.join("state.json");
        let metadata = match fs::metadata(&file) {
            Ok(meta) => Some(meta),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        let now = Timestamp::now().as_millisecond();
        let (snapshot, changed) = match self.cached.take() {
            Some((previous, mut snapshot))
                if action.is_none()
                    && unchanged(previous.as_ref(), metadata.as_ref())
                    && snapshot
                        .state
                        .timer
                        .as_ref()
                        .and_then(|t| t.deadline())
                        .is_none_or(|end| now < end) =>
            {
                snapshot.now = now;
                snapshot.expired = false;
                (snapshot, false)
            }
            _ => (update_in(&self.directory, action)?, true),
        };
        // Capture identity before reading. A replacement after the locked
        // read must invalidate this snapshot on the very next poll.
        let (_, current) = self.cached.insert((metadata, snapshot));
        Ok(MenuUpdate {
            snapshot: current,
            changed,
        })
    }
}

fn unchanged(a: Option<&fs::Metadata>, b: Option<&fs::Metadata>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    // Atomic replacement changes the inode even for edits of the same size.
    // Also detect in-place edits and permission changes.
    a.dev() == b.dev()
        && a.ino() == b.ino()
        && a.len() == b.len()
        && a.mtime() == b.mtime()
        && a.mtime_nsec() == b.mtime_nsec()
        && a.ctime() == b.ctime()
        && a.ctime_nsec() == b.ctime_nsec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timer::{Action, Mode};

    fn fixture() -> (tempfile::TempDir, MenuReader) {
        let dir = tempfile::tempdir().unwrap();
        let reader = MenuReader {
            directory: dir.path().into(),
            cached: None,
        };
        (dir, reader)
    }

    #[test]
    fn browsing_uses_the_displayed_history_until_the_next_refresh() {
        let (dir, mut reader) = fixture();
        reader.update(Some(Action::Quick)).unwrap();
        reader.update(Some(Action::Stop { note: None })).unwrap();
        assert_eq!(reader.displayed().unwrap().history.len(), 1);
        fs::remove_file(dir.path().join("state.json")).unwrap();
        assert_eq!(reader.displayed().unwrap().history.len(), 1);
        reader.poll().unwrap();
        assert!(reader.displayed().unwrap().history.is_empty());
    }

    #[test]
    fn hidden_panel_receives_new_idle_settings_but_skips_repeated_ticks() {
        let (dir, mut reader) = fixture();
        reader.poll().unwrap();
        assert!(!reader.poll().unwrap().needs_panel(false));
        assert!(reader.poll().unwrap().needs_panel(true));
        update_in(
            dir.path(),
            Some(Action::Select {
                task: "Poppo".into(),
                minutes: Some(32),
            }),
        )
        .unwrap();
        let edited = reader.poll().unwrap();
        assert!(edited.needs_panel(false));
        assert_eq!(edited.snapshot.state.focus_minutes(), 32);
        assert!(!reader.poll().unwrap().needs_panel(false));
        update_in(dir.path(), Some(Action::Quick)).unwrap();
        assert!(!reader.poll().unwrap().needs_panel(false));
        update_in(dir.path(), Some(Action::Stop { note: None })).unwrap();
        assert!(reader.poll().unwrap().needs_panel(false));
    }

    #[test]
    fn picks_up_writes_replacements_removal_and_recovery() {
        let (dir, mut reader) = fixture();
        let file = dir.path().join("state.json");
        assert!(reader.poll().unwrap().snapshot.state.timer.is_none());
        for text in ["one", "two"] {
            update_in(dir.path(), Some(Action::Note { text: text.into() })).unwrap();
            assert_eq!(reader.poll().unwrap().snapshot.state.note, text);
        }
        let good = fs::read(&file).unwrap();
        fs::write(&file, b"{").unwrap();
        assert!(reader.poll().is_err());
        assert!(reader.poll().is_err());
        assert_eq!(fs::read(&file).unwrap(), b"{");
        fs::write(&file, good).unwrap();
        assert_eq!(reader.poll().unwrap().snapshot.state.note, "two");
        fs::remove_file(&file).unwrap();
        assert!(reader.poll().unwrap().snapshot.state.note.is_empty());
    }

    #[test]
    fn a_cached_timer_still_expires_once_and_a_paused_one_does_not() {
        let (dir, mut reader) = fixture();
        let file = dir.path().join("state.json");
        update_in(dir.path(), Some(Action::Quick)).unwrap();
        update_in(dir.path(), Some(Action::Pause)).unwrap();
        for _ in 0..2 {
            assert!(
                reader
                    .poll()
                    .unwrap()
                    .snapshot
                    .state
                    .timer
                    .as_ref()
                    .unwrap()
                    .since_ms
                    .is_none()
            );
        }
        // Prime a matching file and snapshot just as if the clock advanced
        // while the app was asleep. There is no write between the polls.
        let mut running = update_in(dir.path(), Some(Action::Resume)).unwrap();
        let timer = running.state.timer.as_mut().unwrap();
        timer.started_ms = running.now - 25 * 60_000;
        timer.since_ms = Some(timer.started_ms);
        fs::write(&file, serde_json::to_vec(&running.state).unwrap()).unwrap();
        reader.cached = Some((Some(file.metadata().unwrap()), running));
        let first = reader.poll().unwrap().snapshot;
        assert!(first.expired);
        assert_eq!(first.state.timer.as_ref().unwrap().mode, Mode::Break);
        let next = reader.poll().unwrap().snapshot;
        assert!(!next.expired);
        assert_eq!(next.state.history.len(), 1);
    }
}
