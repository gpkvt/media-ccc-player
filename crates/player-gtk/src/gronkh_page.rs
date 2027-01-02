//! Lists the streams of gronkh.tv and plays them.

use crate::{
    history::WatchHistory,
    playback::format_time,
    progress::ProgressBars,
    video_window::{self, VideoDetails, label},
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
    search.set_hexpand(true);
    let reload = gtk::Button::from_icon_name("view-refresh-symbolic");
    reload.set_tooltip_text(Some("Reload the streams"));
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.append(&search);
    header.append(&reload);
    root.append(&header);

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

    let reloaded = Rc::downgrade(&streams);
    reload.connect_clicked(move |_| {
        if let Some(streams) = reloaded.upgrade() {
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
            let details = VideoDetails {
                id: &stream.id,
                title: &stream.title,
                subtitle: &format!("Gronkh.tv · {}", summary(stream)),
                description: "",
                chapters: &stream.chapters,
                url: &stream.playlist_url,
                is_hls: true,
            };
            video_window::show(&parent, &details, &history);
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
