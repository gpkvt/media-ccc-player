//! Reads and writes the JSON files of the application.

use serde::{Serialize, de::DeserializeOwned};
use std::{fs, io, path::Path};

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
