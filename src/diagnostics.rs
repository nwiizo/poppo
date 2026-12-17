use anyhow::{Context, Result};
use serde_json::json;
use std::{
    env,
    fs::{self, File},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
};

const MAX_BYTES: u64 = 1024 * 1024;
static WRITER: Mutex<()> = Mutex::new(());

pub fn path() -> Result<PathBuf> {
    let directory = match env::var_os("POPPO_HOME").filter(|p| !p.is_empty()) {
        Some(dir) => PathBuf::from(dir).join("logs"),
        None => {
            PathBuf::from(env::var_os("HOME").context("HOME is unset")?).join("Library/Logs/Poppo")
        }
    };
    Ok(directory.join("poppo.jsonl"))
}

// Static event names only. Raw WebKit, Rex and filesystem errors can include
// pane titles, messages, user paths or the entire serialized application state.
pub fn record(event: &'static str) {
    if path().and_then(|p| append(&p, event)).is_err() {
        eprintln!("Poppo: {event}");
    }
}

fn append(path: &Path, event: &'static str) -> Result<()> {
    let _guard = WRITER.lock().unwrap_or_else(|e| e.into_inner());
    let mut line = json!({
        "timestamp":jiff::Timestamp::now().to_string(),
        "version":env!("CARGO_PKG_VERSION"),
        "event":event,
    })
    .to_string();
    line.push('\n');
    fs::create_dir_all(path.parent().context("Missing log directory")?)?;
    if let Ok(meta) = path.symlink_metadata() {
        anyhow::ensure!(meta.is_file(), "Expected a regular log file");
        if meta.len() + line.len() as u64 > MAX_BYTES {
            fs::rename(path, path.with_extension("1.jsonl"))?;
        }
    }
    File::options()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)?
        .write_all(line.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn rotate_only_diagnostics_and_limit_the_fields() {
        let dir = tempfile::tempdir().unwrap();
        let history = dir.path().join("state.json");
        fs::write(&history, "private session").unwrap();
        let log = dir.path().join("logs/poppo.jsonl");
        append(&log, "app_started").unwrap();
        for _ in 0..2 {
            File::options()
                .write(true)
                .open(&log)
                .unwrap()
                .set_len(MAX_BYTES)
                .unwrap();
            append(&log, "rex_incomplete").unwrap();
        }
        append(&log, "rex_recovered").unwrap();
        let entries: Vec<serde_json::Value> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["event"], "rex_incomplete");
        assert_eq!(entries[1]["event"], "rex_recovered");
        assert_eq!(entries[0].as_object().unwrap().len(), 3);
        assert_eq!(log.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(dir.path().join("logs")).unwrap().count(), 2);
        assert_eq!(fs::read_to_string(history).unwrap(), "private session");
    }
}
