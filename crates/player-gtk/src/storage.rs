//! Reads and writes the JSON files of the application.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const DIRECTORY: &str = "rss-feed-video-player";
/// Used before the project was renamed.
const OLD_DIRECTORY: &str = "media-ccc-player";

/// Returns the directory of the application, and moves the feeds and the watch
/// history there if they still have their old place.
pub fn data_directory(user_data: &Path) -> PathBuf {
    let directory = user_data.join(DIRECTORY);
    let old = user_data.join(OLD_DIRECTORY);
    if directory.exists() || !old.exists() {
        return directory;
    }

    match fs::rename(&old, &directory) {
        Ok(()) => directory,
        Err(error) => {
            eprintln!("Could not rename {}: {error}", old.display());
            old
        }
    }
}

/// Returns the default if the file does not exist yet.
pub fn read<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(json) => Ok(serde_json::from_slice(&json)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error),
    }
}

/// Replaces the file in one step, so that a crash cannot leave half of it.
pub fn write(path: &Path, content: &impl Serialize) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }

    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(content)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_files_from_before_the_renaming() {
        let root = std::env::temp_dir().join(format!("{DIRECTORY}-storage-{}", std::process::id()));
        let new = root.join(DIRECTORY);
        assert_eq!(data_directory(&root), new);

        write(&root.join(OLD_DIRECTORY).join("feeds.json"), &["a"]).unwrap();
        assert_eq!(data_directory(&root), new);
        assert_eq!(read::<Vec<String>>(&new.join("feeds.json")).unwrap(), ["a"]);
        assert!(!root.join(OLD_DIRECTORY).exists());

        // An old version that is started again does not replace the new files.
        write(&root.join(OLD_DIRECTORY).join("feeds.json"), &["b"]).unwrap();
        assert_eq!(data_directory(&root), new);
        assert_eq!(read::<Vec<String>>(&new.join("feeds.json")).unwrap(), ["a"]);

        fs::remove_dir_all(root).unwrap();
    }
}
