//! Plays one talk and records the progress in the watch history.

use crate::history::WatchHistory;
use gtk::prelude::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// How far playback moves before the progress is saved again.
const SAVE_INTERVAL_MS: u64 = 10_000;

pub struct TalkPlayer {
    video: gtk::Video,
    history: Rc<WatchHistory>,
    guid: String,
    /// Where the current recording starts, until it has reached that position.
    pending_start_ms: Cell<Option<u64>>,
    last_saved_ms: Cell<u64>,
    on_saved: RefCell<Option<Box<dyn Fn()>>>,
}

impl TalkPlayer {
    pub fn new(video: gtk::Video, history: Rc<WatchHistory>, guid: String) -> Rc<Self> {
        Rc::new(Self {
            video,
            history,
            guid,
            pending_start_ms: Cell::new(None),
            last_saved_ms: Cell::new(0),
            on_saved: RefCell::new(None),
        })
    }

    /// Calls `callback` whenever [`Self::resume_at`] may have changed.
    pub fn connect_saved(&self, callback: impl Fn() + 'static) {
        *self.on_saved.borrow_mut() = Some(Box::new(callback));
    }

    pub fn resume_at(&self) -> Option<u64> {
        self.history.resume_at(&self.guid)
    }

    pub fn play(self: &Rc<Self>, url: &str, start_ms: u64) {
        let stream = gtk::MediaFile::for_file(&gtk::gio::File::for_uri(url));
        self.pending_start_ms.set(Some(start_ms));
        self.last_saved_ms.set(start_ms);

        // Recordings can only seek once their headers are loaded.
        let player = Rc::downgrade(self);
        stream.connect_prepared_notify(move |stream| {
            if let Some(player) = player.upgrade()
                && stream.is_prepared()
            {
                player.seek_to_start(stream);
            }
        });

        let player = Rc::downgrade(self);
        stream.connect_seeking_notify(move |stream| {
            if let Some(player) = player.upgrade() {
                player.finish_start(stream);
            }
        });

        let player = Rc::downgrade(self);
        stream.connect_timestamp_notify(move |stream| {
            if let Some(player) = player.upgrade()
                && position_ms(stream).abs_diff(player.last_saved_ms.get()) >= SAVE_INTERVAL_MS
            {
                player.save();
            }
        });

        // Pausing and reaching the end both stop playing.
        let player = Rc::downgrade(self);
        stream.connect_playing_notify(move |stream| {
            if let Some(player) = player.upgrade()
                && !stream.is_playing()
            {
                player.save();
            }
        });

        self.video.set_autoplay(true);
        self.video.set_media_stream(Some(&stream));
        self.video.set_visible(true);
    }

    /// Continues at the same position in another recording of the talk.
    pub fn switch_to(self: &Rc<Self>, url: &str) {
        let Some(stream) = self.video.media_stream() else {
            return;
        };
        self.save();
        let position = self
            .pending_start_ms
            .get()
            .unwrap_or_else(|| position_ms(&stream));
        self.play(url, position);
    }

    pub fn stop(&self) {
        self.save();
        self.video.set_media_stream(None::<&gtk::MediaStream>);
    }

    fn seek_to_start(&self, stream: &gtk::MediaFile) {
        if let Some(start_ms) = self.pending_start_ms.get()
            && start_ms > 0
        {
            stream.seek(i64::try_from(start_ms * 1_000).unwrap_or(i64::MAX));
        }
        // Without a seek, for example in a live stream, this is the start.
        self.finish_start(stream);
    }

    fn finish_start(&self, stream: &gtk::MediaFile) {
        let is_current = self.video.media_stream().as_ref() == Some(stream.upcast_ref());
        if is_current && stream.is_prepared() && !stream.is_seeking() && stream.error().is_none() {
            self.pending_start_ms.set(None);
        }
    }

    fn save(&self) {
        let Some(stream) = self.video.media_stream() else {
            return;
        };
        // Until the start is reached, the position is not where the viewer is.
        if stream.is_seeking() || self.pending_start_ms.get().is_some() {
            return;
        }

        let position = position_ms(&stream);
        self.last_saved_ms.set(position);
        self.history
            .save(&self.guid, position, to_ms(stream.duration()));
        if let Some(callback) = self.on_saved.borrow().as_ref() {
            callback();
        }
    }
}

fn position_ms(stream: &impl IsA<gtk::MediaStream>) -> u64 {
    to_ms(stream.timestamp())
}

/// GTK counts in microseconds.
fn to_ms(microseconds: i64) -> u64 {
    u64::try_from(microseconds / 1_000).unwrap_or(0)
}

pub fn format_time(milliseconds: u64) -> String {
    let seconds = milliseconds / 1_000;
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);

    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_times() {
        assert_eq!(format_time(91_047), "1:31");
        assert_eq!(format_time(3_600_000), "1:00:00");
        assert_eq!(format_time(39_195_000), "10:53:15");
    }
}
