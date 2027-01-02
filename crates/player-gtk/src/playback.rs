//! Plays one talk and records the progress in the watch history.

use crate::history::WatchHistory;
use gtk::{gio, glib, prelude::*};
use player_core::hls;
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
    /// A newer request or stopping makes a pending one obsolete.
    request: Cell<u64>,
    on_saved: RefCell<Option<Box<dyn Fn()>>>,
    error_label: gtk::Label,
}

impl TalkPlayer {
    pub fn new(video: gtk::Video, history: Rc<WatchHistory>, guid: String) -> Rc<Self> {
        let error_label = gtk::Label::new(None);
        error_label.set_xalign(0.0);
        error_label.set_wrap(true);
        error_label.set_visible(false);
        error_label.add_css_class("error");

        Rc::new(Self {
            video,
            history,
            guid,
            pending_start_ms: Cell::new(None),
            last_saved_ms: Cell::new(0),
            request: Cell::new(0),
            on_saved: RefCell::new(None),
            error_label,
        })
    }

    /// Explains why playback failed. Hidden otherwise.
    pub fn error_label(&self) -> &gtk::Label {
        &self.error_label
    }

    /// Adds buttons to start or resume. They call `play` with the position in
    /// milliseconds.
    pub fn add_buttons(self: &Rc<Self>, controls: &gtk::Box, play: impl Fn(u64) + Clone + 'static) {
        let resume = gtk::Button::new();
        let start_over = gtk::Button::with_label("Start over");
        controls.append(&resume);
        controls.append(&start_over);

        let resume_play = play.clone();
        let player = Rc::clone(self);
        resume.connect_clicked(move |_| resume_play(player.resume_at().unwrap_or(0)));
        start_over.connect_clicked(move |_| play(0));

        let player = Rc::downgrade(self);
        let update = move || {
            let resume_at = player.upgrade().and_then(|player| player.resume_at());
            resume.set_label(&match resume_at {
                Some(position) => format!("▶ Resume at {}", format_time(position)),
                None => "▶ Play".to_owned(),
            });
            start_over.set_visible(resume_at.is_some());
        };
        update();
        *self.on_saved.borrow_mut() = Some(Box::new(update));
    }

    /// Saves and stops when `window` closes or the application quits.
    pub fn stop_with(self: &Rc<Self>, window: &gtk::Window) {
        // Quitting the application does not close its other windows first.
        if let Some(app) = gio::Application::default() {
            let player = Rc::downgrade(self);
            app.connect_shutdown(move |_| {
                if let Some(player) = player.upgrade() {
                    player.stop();
                }
            });
        }

        let player = Rc::clone(self);
        window.connect_unrealize(move |_| player.stop());
    }

    fn resume_at(&self) -> Option<u64> {
        self.history.resume_at(&self.guid)
    }

    pub fn play(self: &Rc<Self>, url: &str, start_ms: u64) {
        let stream = gtk::MediaFile::for_file(&gio::File::for_uri(url));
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
        stream.connect_timestamp_notify(move |stream| {
            let Some(player) = player.upgrade() else {
                return;
            };
            player.finish_start(stream);
            if position_ms(stream).abs_diff(player.last_saved_ms.get()) >= SAVE_INTERVAL_MS {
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

        let player = Rc::downgrade(self);
        stream.connect_error_notify(move |stream| {
            if let Some(player) = player.upgrade()
                && let Some(error) = stream.error()
            {
                player.error_label.set_text(&format!(
                    "Playback failed: {}",
                    short_error(error.message())
                ));
                player.error_label.set_visible(true);
            }
        });

        self.error_label.set_visible(false);
        self.video.set_autoplay(true);
        self.video.set_media_stream(Some(&stream));
        self.video.set_visible(true);
    }

    /// Plays the best quality of an HLS playlist.
    ///
    /// GStreamer can hang for good when it seeks while it changes the quality.
    /// It does that right after the start, which is also when playback jumps to
    /// a chapter or resumes.
    pub fn play_hls(self: &Rc<Self>, url: &str, start_ms: u64) {
        let request = self.request.get() + 1;
        self.request.set(request);

        let player = Rc::downgrade(self);
        let url = url.to_owned();
        glib::spawn_future_local(async move {
            let playlist = url.clone();
            let best = gio::spawn_blocking(move || hls::fetch_best_playlist(&playlist)).await;
            if let Some(player) = player.upgrade()
                && player.request.get() == request
            {
                // If this failed, so does playback, and the error label says why.
                let best = best.ok().and_then(Result::ok).unwrap_or(url);
                player.play(&best, start_ms);
            }
        });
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

    fn stop(&self) {
        self.request.set(self.request.get() + 1);
        self.save();
        self.video.set_media_stream(None::<&gtk::MediaStream>);
    }

    fn seek_to_start(&self, stream: &gtk::MediaFile) {
        if let Some(start_ms) = self.pending_start_ms.get()
            && start_ms > 0
        {
            stream.seek(i64::try_from(start_ms * 1_000).unwrap_or(i64::MAX));
        }
    }

    /// The position stays at zero for a moment, even after seeking.
    fn finish_start(&self, stream: &gtk::MediaFile) {
        let is_current = self.video.media_stream().as_ref() == Some(stream.upcast_ref());
        if is_current && !stream.is_seeking() && stream.timestamp() > 0 {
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

/// GStreamer puts the failing element first and adds debug details below.
fn short_error(message: &str) -> &str {
    let line = message.lines().next().unwrap_or_default();
    match line.strip_prefix("Error from element ") {
        Some(rest) => rest.split_once(": ").map_or(rest, |(_, reason)| reason),
        None => line,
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
    fn shortens_errors() {
        let message = "Error from element /GstPlayBin:playbin/GstSoupHTTPSrc:source: \
            Could not connect.\nInternal data stream error.\ngstbasesrc.c(3177)";
        assert_eq!(short_error(message), "Could not connect.");
        assert_eq!(short_error("No such file"), "No such file");
    }

    #[test]
    fn formats_times() {
        assert_eq!(format_time(91_047), "1:31");
        assert_eq!(format_time(3_600_000), "1:00:00");
        assert_eq!(format_time(39_195_000), "10:53:15");
    }
}
