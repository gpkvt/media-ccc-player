//! Lists the streams of gronkh.tv and plays them.

use crate::{
    history::WatchHistory,
    playback::{TalkPlayer, format_time},
    player_window,
    progress::ProgressBars,
};
use gtk::{glib, prelude::*};
use player_core::gronkh::{GronkhClient, Stream, StreamPage};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

type PageResult = Arc<Mutex<Option<Result<StreamPage, String>>>>;

struct StreamList {
    search: gtk::SearchEntry,
    status: gtk::Label,
    list: gtk::ListBox,
    load_more: gtk::Button,
    progress: Rc<ProgressBars>,
    streams: RefCell<Vec<Stream>>,
    /// The last page that was loaded, counted from 1.
    page: Cell<u32>,
    /// A newer search makes pending results obsolete.
    generation: Cell<u64>,
}

/// Builds the page. Nothing is loaded before it is shown for the first time.
pub fn build(window: &gtk::Window, history: &Rc<WatchHistory>) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search streams"));
    root.append(&search);

    let status = gtk::Label::new(None);
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.add_css_class("dim-label");
    root.append(&status);

    let list = gtk::ListBox::new();
    list.set_activate_on_single_click(true);
    list.add_css_class("boxed-list");

    let load_more = gtk::Button::with_label("Load more");
    load_more.set_halign(gtk::Align::Center);
    load_more.set_visible(false);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.append(&list);
    content.append(&load_more);
    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    root.append(&scrolled);

    let streams = Rc::new(StreamList {
        search,
        status,
        list,
        load_more,
        progress: ProgressBars::new(history),
        streams: RefCell::default(),
        page: Cell::new(0),
        generation: Cell::new(0),
    });

    let shown = Rc::clone(&streams);
    root.connect_map(move |_| {
        if shown.generation.get() == 0 {
            shown.load(1);
        }
    });

    let searched = Rc::downgrade(&streams);
    streams.search.connect_search_changed(move |_| {
        if let Some(streams) = searched.upgrade() {
            streams.load(1);
        }
    });

    let continued = Rc::downgrade(&streams);
    streams.load_more.connect_clicked(move |_| {
        if let Some(streams) = continued.upgrade() {
            streams.load(streams.page.get() + 1);
        }
    });

    let activated = Rc::downgrade(&streams);
    let parent = window.downgrade();
    let history = Rc::clone(history);
    streams.list.connect_row_activated(move |_, row| {
        if let (Some(streams), Some(parent)) = (activated.upgrade(), parent.upgrade())
            && let Some(stream) = streams.streams.borrow().get(row.index() as usize)
        {
            show_stream_window(&parent, stream, &history);
        }
    });

    root
}

impl StreamList {
    fn load(self: &Rc<Self>, page: u32) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.load_more.set_visible(false);
        self.status.set_text("Loading streams…");

        let result: PageResult = Arc::default();
        let worker_result = Arc::clone(&result);
        let query = self.search.text().to_string();
        thread::spawn(move || {
            let fetched = GronkhClient::new()
                .fetch_streams(&query, page)
                .map_err(|error| error.to_string());
            *worker_result.lock().expect("stream result mutex poisoned") = Some(fetched);
        });

        let streams = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(100), move || {
            let Some(streams) = streams.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if streams.generation.get() != generation {
                return glib::ControlFlow::Break;
            }
            let fetched = result.lock().expect("stream result mutex poisoned").take();
            let Some(fetched) = fetched else {
                return glib::ControlFlow::Continue;
            };

            streams.show(page, fetched);
            glib::ControlFlow::Break
        });
    }

    fn show(&self, page: u32, fetched: Result<StreamPage, String>) {
        if page == 1 {
            self.progress.clear();
            self.streams.borrow_mut().clear();
            while let Some(row) = self.list.first_child() {
                self.list.remove(&row);
            }
        }

        match fetched {
            Ok(fetched) => {
                self.page.set(page);
                for stream in &fetched.streams {
                    self.list.append(&self.row(stream));
                }
                self.streams.borrow_mut().extend(fetched.streams);
                self.load_more.set_label("Load more");
                self.load_more.set_visible(fetched.has_more);
                self.status.set_text(&match self.streams.borrow().len() {
                    0 => "No streams found".to_owned(),
                    1 => "1 stream".to_owned(),
                    count if fetched.has_more => format!("{count} streams · More available"),
                    count => format!("{count} streams"),
                });
            }
            Err(error) => {
                self.page.set(page - 1);
                self.status
                    .set_text(&format!("Could not load streams: {error}"));
                self.load_more.set_label("Try again");
                self.load_more.set_visible(true);
            }
        }
    }

    fn row(&self, stream: &Stream) -> gtk::Box {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 5);
        content.set_margin_top(9);
        content.set_margin_bottom(9);
        content.set_margin_start(12);
        content.set_margin_end(12);

        content.append(&label(&stream.title, "heading"));
        content.append(&label(&summary(stream), "dim-label"));

        let mut topics: Vec<&str> = Vec::new();
        for chapter in &stream.chapters {
            if !topics.contains(&chapter.title.as_str()) {
                topics.push(&chapter.title);
            }
        }
        if !topics.is_empty() {
            content.append(&label(&topics.join(", "), "dim-label"));
        }

        content.append(&self.progress.add(&stream.id));
        content
    }
}

fn label(text: &str, css_class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class(css_class);
    label
}

/// For example "#1138 · 20.12.2026 · 11:03:18".
fn summary(stream: &Stream) -> String {
    let episode = stream.episode.as_ref().map(|episode| format!("#{episode}"));
    let date = stream.date.map(|date| date.format("%d.%m.%Y").to_string());
    let duration =
        (stream.duration_seconds > 0).then(|| format_time(stream.duration_seconds * 1_000));

    [episode, date, duration]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Calls `play` with the playlist of the best quality.
///
/// GStreamer can hang for good when it seeks while it changes the quality. It
/// does that right after the start, which is also when chapters are sought.
fn with_best_playlist(playlist_url: &str, play: impl FnOnce(&str) + 'static) {
    let result: Arc<Mutex<Option<String>>> = Arc::default();
    let worker_result = Arc::clone(&result);
    let url = playlist_url.to_owned();
    thread::spawn(move || {
        // If this fails, so does playback, and the player explains why.
        let best = GronkhClient::new().fetch_best_playlist(&url).unwrap_or(url);
        *worker_result.lock().expect("playlist mutex poisoned") = Some(best);
    });

    let mut play = Some(play);
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let Some(url) = result.lock().expect("playlist mutex poisoned").take() else {
            return glib::ControlFlow::Continue;
        };
        if let Some(play) = play.take() {
            play(&url);
        }
        glib::ControlFlow::Break
    });
}

/// Streams run for hours, so each chapter can be started.
fn show_stream_window(parent: &gtk::Window, stream: &Stream, history: &Rc<WatchHistory>) {
    let window = gtk::Window::builder()
        .title(&stream.title)
        .default_width(1200)
        .default_height(820)
        .transient_for(parent)
        .modal(false)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_end(8);
    content.append(&label(&stream.title, "title-1"));
    content.append(&label(
        &format!("Gronkh.tv · {}", summary(stream)),
        "dim-label",
    ));

    let video = gtk::Video::new();
    video.set_visible(false);
    let player = TalkPlayer::new(video.clone(), Rc::clone(history), stream.id.clone());
    let play = {
        let player = Rc::clone(&player);
        let url = stream.playlist_url.clone();
        let window = window.downgrade();
        let latest_request = Rc::new(Cell::new(0_u64));
        move |start_ms| {
            let request = latest_request.get() + 1;
            latest_request.set(request);

            let player = Rc::clone(&player);
            let window = window.clone();
            let latest_request = Rc::clone(&latest_request);
            with_best_playlist(&url, move |url| {
                let is_open = window.upgrade().is_some_and(|window| window.is_visible());
                if is_open && latest_request.get() == request {
                    player.play(url, start_ms);
                }
            });
        }
    };

    if !stream.chapters.is_empty() {
        content.append(&label("Chapters", "title-3"));

        let chapters = gtk::ListBox::new();
        chapters.set_selection_mode(gtk::SelectionMode::None);
        chapters.add_css_class("boxed-list");
        for chapter in &stream.chapters {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            row.set_margin_top(9);
            row.set_margin_bottom(9);
            row.set_margin_start(12);
            row.set_margin_end(12);
            let title = label(&chapter.title, "heading");
            title.set_hexpand(true);
            row.append(&title);
            row.append(&label(
                &format_time(chapter.start_seconds * 1_000),
                "dim-label",
            ));
            chapters.append(&row);
        }

        let starts: Vec<u64> = stream
            .chapters
            .iter()
            .map(|chapter| chapter.start_seconds * 1_000)
            .collect();
        let play_chapter = play.clone();
        chapters.connect_row_activated(move |_, row| {
            if let Some(start_ms) = starts.get(row.index() as usize) {
                play_chapter(*start_ms);
            }
        });
        content.append(&chapters);
    }

    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    root.append(&scrolled);
    root.append(player.error_label());

    let controls = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    player.add_buttons(&controls, play);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    close.set_hexpand(true);
    let close_window = window.downgrade();
    close.connect_clicked(move |_| {
        if let Some(window) = close_window.upgrade() {
            window.close();
        }
    });
    controls.append(&close);
    root.append(&controls);

    player.stop_with(&window);
    player_window::set_content(&window, &video, &root);
    window.present();
}
