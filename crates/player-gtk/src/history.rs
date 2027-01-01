//! Remembers how far each talk was watched, on this computer only.

use player_core::history::resume_position;
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Deserialize, Serialize)]
struct Progress {
    position_ms: u64,
    duration_ms: u64,
}

/// Progress belongs to the talk's GUID, so all versions of a talk share it.
pub struct WatchHistory {
    path: PathBuf,
    entries: RefCell<BTreeMap<String, Progress>>,
}

impl WatchHistory {
    pub fn load(path: PathBuf) -> Self {
        let entries = read(&path).unwrap_or_else(|error| {
            eprintln!("Could not read {}: {error}", path.display());
            BTreeMap::new()
        });

        Self {
            path,
            entries: RefCell::new(entries),
        }
    }

    /// Where to resume, or `None` to start from the beginning.
    pub fn resume_at(&self, guid: &str) -> Option<u64> {
        let progress = *self.entries.borrow().get(guid)?;
        resume_position(progress.position_ms, progress.duration_ms)
    }

    /// Finished and barely started talks are forgotten.
    pub fn save(&self, guid: &str, position_ms: u64, duration_ms: u64) {
        let mut entries = self.entries.borrow_mut();
        if resume_position(position_ms, duration_ms).is_some() {
            let progress = Progress {
                position_ms,
                duration_ms,
            };
            entries.insert(guid.to_owned(), progress);
        } else if entries.remove(guid).is_none() {
            return;
        }

        if let Err(error) = write(&self.path, &entries) {
            eprintln!("Could not save {}: {error}", self.path.display());
        }
    }
}

fn read(path: &Path) -> io::Result<BTreeMap<String, Progress>> {
    match fs::read(path) {
        Ok(json) => Ok(serde_json::from_slice(&json)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(error),
    }
}

/// Replaces the file in one step, so that a crash cannot leave half of it.
fn write(path: &Path, entries: &BTreeMap<String, Progress>) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }

    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(entries)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: u64 = 3_600_000;

    /// A history file in its own directory, removed after the test.
    struct TestFile(PathBuf);

    impl TestFile {
        fn new(name: &str) -> Self {
            let directory = format!("media-ccc-player-{name}-{}", std::process::id());
            Self(std::env::temp_dir().join(directory))
        }

        fn load(&self) -> WatchHistory {
            WatchHistory::load(self.0.join("history.json"))
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn keeps_progress_after_a_restart() {
        let file = TestFile::new("restart");
        assert_eq!(file.load().resume_at("talk"), None);

        file.load().save("talk", HOUR / 2, HOUR);

        assert_eq!(file.load().resume_at("talk"), Some(HOUR / 2));
        assert_eq!(file.load().resume_at("other"), None);
    }

    #[test]
    fn forgets_finished_talks() {
        let file = TestFile::new("finished");
        let history = file.load();
        history.save("talk", HOUR / 2, HOUR);
        history.save("other", HOUR / 4, HOUR);

        history.save("talk", HOUR, HOUR);

        assert_eq!(history.resume_at("talk"), None);
        assert_eq!(file.load().resume_at("talk"), None);
        assert_eq!(file.load().resume_at("other"), Some(HOUR / 4));
    }

    #[test]
    fn starts_empty_when_the_file_is_damaged() {
        let file = TestFile::new("damaged");
        fs::create_dir_all(&file.0).unwrap();
        fs::write(file.0.join("history.json"), "{").unwrap();

        let history = file.load();
        assert_eq!(history.resume_at("talk"), None);

        history.save("talk", HOUR / 2, HOUR);
        assert_eq!(file.load().resume_at("talk"), Some(HOUR / 2));
    }
}
