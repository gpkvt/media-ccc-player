//! Remembers the feeds that were added, on this computer only.

use crate::storage;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, fs, io, path::PathBuf};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SavedFeed {
    pub url: String,
    pub title: String,
}

/// All feeds in the order in which they were added.
pub struct FeedStore {
    path: PathBuf,
    feeds: RefCell<Vec<SavedFeed>>,
}

impl FeedStore {
    pub fn load(path: PathBuf) -> Self {
        let feeds = storage::read(&path).unwrap_or_else(|error| {
            eprintln!("Could not read {}: {error}", path.display());
            // Saving would replace the list, so keep it for a repair by hand.
            let _ = fs::rename(&path, path.with_extension("damaged"));
            Vec::new()
        });

        Self {
            path,
            feeds: RefCell::new(feeds),
        }
    }

    pub fn all(&self) -> Vec<SavedFeed> {
        self.feeds.borrow().clone()
    }

    pub fn contains(&self, url: &str) -> bool {
        self.feeds.borrow().iter().any(|feed| feed.url == url)
    }

    pub fn add(&self, feed: SavedFeed) -> io::Result<()> {
        self.change(|feeds| {
            if !feeds.iter().any(|known| known.url == feed.url) {
                feeds.push(feed);
            }
        })
    }

    pub fn remove(&self, url: &str) -> io::Result<()> {
        self.change(|feeds| feeds.retain(|feed| feed.url != url))
    }

    /// Without the file, a change would silently be lost on exit.
    fn change(&self, change: impl FnOnce(&mut Vec<SavedFeed>)) -> io::Result<()> {
        let mut feeds = self.all();
        change(&mut feeds);
        storage::write(&self.path, &feeds)?;
        self.feeds.replace(feeds);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(name: &str) -> SavedFeed {
        SavedFeed {
            url: format!("https://example.com/{name}"),
            title: name.to_owned(),
        }
    }

    #[test]
    fn keeps_feeds_after_a_restart() {
        let directory = std::env::temp_dir().join(format!(
            "rss-feed-video-player-feeds-{}",
            std::process::id()
        ));
        let path = directory.join("feeds.json");

        let store = FeedStore::load(path.clone());
        store.add(feed("a")).unwrap();
        store.add(feed("b")).unwrap();
        store.add(feed("a")).unwrap();
        store.add(feed("c")).unwrap();
        store.remove(&feed("b").url).unwrap();

        let store = FeedStore::load(path.clone());
        assert_eq!(store.all(), [feed("a"), feed("c")]);
        assert!(store.contains(&feed("a").url));
        assert!(!store.contains(&feed("b").url));

        // A damaged list is kept, and new feeds can still be added.
        fs::write(&path, "[").unwrap();
        let store = FeedStore::load(path.clone());
        assert!(store.all().is_empty());
        store.add(feed("d")).unwrap();
        assert_eq!(fs::read(path.with_extension("damaged")).unwrap(), b"[");

        fs::remove_dir_all(directory).unwrap();
    }
}
