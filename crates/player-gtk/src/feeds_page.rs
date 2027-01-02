//! Lists and plays the videos of any number of feeds.

use crate::{
    feeds::{FeedStore, SavedFeed},
    history::WatchHistory,
    playback::format_time,
    progress::ProgressBars,
    video_window::{self, VideoDetails, label},
};
use gtk::{gio, glib, prelude::*};
use player_core::feed::{Feed, FeedVideo, feed_address, fetch_feed};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

/// Feeds can have thousands of videos, too many for one list.
const PAGE_SIZE: usize = 50;
const NO_FEEDS: &str = "No feeds yet. Paste the address of an RSS or Atom feed with videos above.";

enum Loaded {
    Pending,
    Ready(Rc<Feed>),
    Failed(String),
}

/// A video and the feed that it belongs to.
#[derive(Clone)]
struct Entry {
    feed_url: Rc<str>,
    feed: Rc<Feed>,
    index: usize,
}

impl Entry {
    fn video(&self) -> &FeedVideo {
        &self.feed.videos[self.index]
    }

    /// Different feeds can use the same IDs.
    fn history_id(&self) -> String {
        format!("{}#{}", self.feed_url, self.video().id)
    }

    fn summary(&self) -> String {
        let video = self.video();
        let date = video.date.map(|date| date.format("%d.%m.%Y").to_string());
        let duration =
            (video.duration_seconds > 0).then(|| format_time(video.duration_seconds * 1_000));

        [Some(self.feed.title.clone()), date, duration]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

struct FeedsPage {
    address: gtk::Entry,
    add: gtk::Button,
    refresh: gtk::Button,
    message: gtk::Label,
    sidebar: gtk::ScrolledWindow,
    feed_list: gtk::ListBox,
    search: gtk::SearchEntry,
    status: gtk::Label,
    videos: gtk::ListBox,
    scrolled: gtk::ScrolledWindow,
    load_more: gtk::Button,
    progress: Rc<ProgressBars>,
    store: Rc<FeedStore>,
    loaded: RefCell<HashMap<String, Loaded>>,
    /// The second line of each feed in the list.
    notes: RefCell<HashMap<String, gtk::Label>>,
    /// The address of the selected feed, or `None` for all feeds.
    selected: RefCell<Option<String>>,
    entries: RefCell<Vec<Entry>>,
    shown: Cell<usize>,
}

/// Builds the page. Nothing is loaded before it is shown for the first time.
pub fn build(window: &gtk::Window, store: &Rc<FeedStore>, history: &Rc<WatchHistory>) -> gtk::Box {
    let page = Rc::new(FeedsPage {
        address: gtk::Entry::new(),
        add: gtk::Button::with_label("Add feed"),
        refresh: gtk::Button::from_icon_name("view-refresh-symbolic"),
        message: gtk::Label::new(None),
        sidebar: gtk::ScrolledWindow::new(),
        feed_list: gtk::ListBox::new(),
        search: gtk::SearchEntry::new(),
        status: gtk::Label::new(None),
        videos: gtk::ListBox::new(),
        scrolled: gtk::ScrolledWindow::new(),
        load_more: gtk::Button::with_label("Load more"),
        progress: ProgressBars::new(history),
        store: Rc::clone(store),
        loaded: RefCell::default(),
        notes: RefCell::default(),
        selected: RefCell::default(),
        entries: RefCell::default(),
        shown: Cell::new(0),
    });
    let root = page.layout();
    page.connect(window, history);

    let shown = Rc::clone(&page);
    let is_first = Cell::new(true);
    root.connect_map(move |_| {
        if is_first.replace(false) {
            shown.show_feeds();
            shown.load_all();
        }
    });
    root
}

impl FeedsPage {
    fn layout(&self) -> gtk::Box {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);

        self.address
            .set_placeholder_text(Some("Address of an RSS or Atom feed"));
        self.address.set_hexpand(true);
        self.refresh.set_tooltip_text(Some("Reload all feeds"));
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        header.append(&self.address);
        header.append(&self.add);
        header.append(&self.refresh);
        root.append(&header);

        self.message.set_xalign(0.0);
        self.message.set_wrap(true);
        self.message.set_visible(false);
        root.append(&self.message);

        self.feed_list.add_css_class("boxed-list");
        self.feed_list.set_valign(gtk::Align::Start);
        self.sidebar
            .set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        self.sidebar.set_width_request(200);
        self.sidebar.set_margin_end(8);
        self.sidebar.set_child(Some(&self.feed_list));

        self.search.set_placeholder_text(Some("Search videos"));
        self.status.set_xalign(0.0);
        self.status.set_wrap(true);
        self.status.add_css_class("dim-label");
        self.videos.set_activate_on_single_click(true);
        self.videos.add_css_class("boxed-list");
        self.load_more.set_halign(gtk::Align::Center);
        self.load_more.set_visible(false);

        let list = gtk::Box::new(gtk::Orientation::Vertical, 10);
        list.append(&self.videos);
        list.append(&self.load_more);
        self.scrolled.set_vexpand(true);
        self.scrolled
            .set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        self.scrolled.set_child(Some(&list));

        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.set_hexpand(true);
        content.set_margin_start(8);
        content.append(&self.search);
        content.append(&self.status);
        content.append(&self.scrolled);

        let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
        paned.set_start_child(Some(&self.sidebar));
        paned.set_end_child(Some(&content));
        paned.set_resize_start_child(false);
        paned.set_shrink_start_child(false);
        paned.set_shrink_end_child(false);
        paned.set_position(300);
        paned.set_vexpand(true);
        root.append(&paned);
        root
    }

    fn connect(self: &Rc<Self>, window: &gtk::Window, history: &Rc<WatchHistory>) {
        let page = Rc::downgrade(self);
        self.add.connect_clicked(move |_| {
            if let Some(page) = page.upgrade() {
                page.add_feed();
            }
        });
        let add = self.add.downgrade();
        self.address.connect_activate(move |_| {
            if let Some(add) = add.upgrade() {
                add.emit_clicked();
            }
        });

        let page = Rc::downgrade(self);
        self.refresh.connect_clicked(move |_| {
            if let Some(page) = page.upgrade() {
                page.message.set_visible(false);
                page.load_all();
            }
        });

        let page = Rc::downgrade(self);
        self.feed_list.connect_row_selected(move |_, row| {
            if let (Some(page), Some(row)) = (page.upgrade(), row) {
                let feed = (row.index() as usize)
                    .checked_sub(1)
                    .and_then(|index| page.store.all().into_iter().nth(index));
                page.selected.replace(feed.map(|feed| feed.url));
                page.show_videos();
            }
        });

        let page = Rc::downgrade(self);
        self.search.connect_search_changed(move |_| {
            if let Some(page) = page.upgrade() {
                page.show_videos();
            }
        });

        let page = Rc::downgrade(self);
        self.load_more.connect_clicked(move |_| {
            if let Some(page) = page.upgrade() {
                page.show_more(PAGE_SIZE);
            }
        });

        let page = Rc::downgrade(self);
        let parent = window.downgrade();
        let history = Rc::clone(history);
        self.videos.connect_row_activated(move |_, row| {
            if let (Some(page), Some(parent)) = (page.upgrade(), parent.upgrade())
                && let Some(entry) = page.entries.borrow().get(row.index() as usize)
            {
                let video = entry.video();
                let details = VideoDetails {
                    id: &entry.history_id(),
                    title: &video.title,
                    subtitle: &entry.summary(),
                    description: &video.description,
                    chapters: &[],
                    url: &video.url,
                    is_hls: video.is_hls,
                };
                video_window::show(&parent, &details, &history);
            }
        });
    }

    /// Adds the typed feed once it turned out to have videos.
    fn add_feed(self: &Rc<Self>) {
        let url = match feed_address(&self.address.text()) {
            Ok(url) => url,
            Err(error) => return self.show_message(&format!("Could not add the feed: {error}.")),
        };
        if self.store.contains(&url) {
            return self.show_message("This feed was already added.");
        }

        self.add.set_sensitive(false);
        self.address.set_sensitive(false);
        self.show_message("Checking the feed…");

        let page = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let fetched = fetch(url.clone()).await;
            let Some(page) = page.upgrade() else {
                return;
            };
            page.add.set_sensitive(true);
            page.address.set_sensitive(true);

            let added = fetched.and_then(|feed| {
                if feed.videos.is_empty() {
                    return Err("it has no videos that can be played".to_owned());
                }
                let saved = SavedFeed {
                    url: url.clone(),
                    title: feed.title.clone(),
                };
                page.store.add(saved).map_err(|error| error.to_string())?;
                Ok(feed)
            });
            match added {
                Ok(feed) => {
                    page.address.set_text("");
                    page.message.set_visible(false);
                    page.loaded
                        .borrow_mut()
                        .insert(url.clone(), Loaded::Ready(Rc::new(feed)));
                    page.selected.replace(Some(url));
                    page.show_feeds();
                }
                Err(error) => {
                    page.show_message(&format!("Could not add the feed: {error}."));
                }
            }
        });
    }

    fn remove_feed(self: &Rc<Self>, feed: &SavedFeed) {
        if let Err(error) = self.store.remove(&feed.url) {
            return self.show_message(&format!("Could not remove the feed: {error}."));
        }

        self.loaded.borrow_mut().remove(&feed.url);
        if self.selected.borrow().as_ref() == Some(&feed.url) {
            self.selected.replace(None);
        }
        // This also allows to undo it.
        self.address.set_text(&feed.url);
        self.show_message(&format!(
            "Removed “{}”. Select “Add feed” to add it again.",
            feed.title
        ));
        self.show_feeds();
    }

    fn show_message(&self, message: &str) {
        self.message.set_text(message);
        self.message.set_visible(true);
    }

    fn load_all(self: &Rc<Self>) {
        for feed in self.store.all() {
            // Keep showing the old videos while a feed is loaded again.
            self.loaded
                .borrow_mut()
                .entry(feed.url.clone())
                .and_modify(|loaded| {
                    if matches!(loaded, Loaded::Failed(_)) {
                        *loaded = Loaded::Pending;
                    }
                })
                .or_insert(Loaded::Pending);
            self.update_note(&feed.url);

            let page = Rc::downgrade(self);
            glib::spawn_future_local(async move {
                let fetched = fetch(feed.url.clone()).await;
                if let Some(page) = page.upgrade()
                    && page.store.contains(&feed.url)
                {
                    page.finish_loading(&feed.url, fetched);
                }
            });
        }
        self.show_status();
    }

    fn finish_loading(&self, url: &str, fetched: Result<Feed, String>) {
        let loaded = match fetched {
            Ok(feed) => Loaded::Ready(Rc::new(feed)),
            Err(error) => Loaded::Failed(error),
        };
        let is_unchanged = match (self.loaded.borrow().get(url), &loaded) {
            (Some(Loaded::Ready(old)), Loaded::Ready(new)) => old == new,
            (Some(Loaded::Ready(old)), Loaded::Failed(error)) => {
                self.show_message(&format!("Could not reload “{}”: {error}.", old.title));
                true
            }
            _ => false,
        };
        if is_unchanged {
            return;
        }

        self.loaded.borrow_mut().insert(url.to_owned(), loaded);
        self.update_note(url);
        let is_shown = self
            .selected
            .borrow()
            .as_deref()
            .is_none_or(|feed| feed == url);
        if is_shown {
            self.show_videos();
        }
    }

    fn show_feeds(self: &Rc<Self>) {
        // Removing the selected row must not select another feed.
        let selected = self.selected.borrow().clone();
        self.notes.borrow_mut().clear();
        while let Some(row) = self.feed_list.first_child() {
            self.feed_list.remove(&row);
        }

        let feeds = self.store.all();
        self.sidebar.set_visible(!feeds.is_empty());
        self.search.set_visible(!feeds.is_empty());
        self.refresh.set_sensitive(!feeds.is_empty());
        let all = feed_row("All feeds");
        self.feed_list.append(&all);

        for feed in &feeds {
            let row = feed_row(&feed.title);
            let note = gtk::Label::new(None);
            note.set_xalign(0.0);
            note.set_ellipsize(gtk::pango::EllipsizeMode::End);
            note.add_css_class("dim-label");
            if let Some(text) = row.first_child().and_downcast::<gtk::Box>() {
                text.append(&note);
            }
            self.notes.borrow_mut().insert(feed.url.clone(), note);
            self.update_note(&feed.url);

            let remove = gtk::Button::from_icon_name("user-trash-symbolic");
            remove.set_tooltip_text(Some("Remove this feed"));
            remove.set_valign(gtk::Align::Center);
            remove.add_css_class("flat");
            let page = Rc::downgrade(self);
            let feed = feed.clone();
            remove.connect_clicked(move |_| {
                if let Some(page) = page.upgrade() {
                    page.remove_feed(&feed);
                }
            });
            row.append(&remove);
            self.feed_list.append(&row);
        }

        let index = feeds
            .iter()
            .position(|feed| Some(&feed.url) == selected.as_ref())
            .map_or(0, |index| index + 1);
        let row = self.feed_list.row_at_index(index as i32);
        self.feed_list.select_row(row.as_ref());
    }

    fn update_note(&self, url: &str) {
        let notes = self.notes.borrow();
        let Some(note) = notes.get(url) else {
            return;
        };
        let (text, tooltip) = match self.loaded.borrow().get(url) {
            Some(Loaded::Ready(feed)) => (count(feed.videos.len()), url.to_owned()),
            Some(Loaded::Failed(error)) => ("Could not be loaded".to_owned(), error.clone()),
            Some(Loaded::Pending) | None => ("Loading…".to_owned(), url.to_owned()),
        };
        note.set_text(&text);
        note.set_tooltip_text(Some(&tooltip));
    }

    /// Lists the videos of the selected feeds that match the search.
    fn show_videos(&self) {
        let query = self.search.text().trim().to_lowercase();
        let selected = self.selected.borrow();
        let loaded = self.loaded.borrow();
        let mut entries = Vec::new();
        for saved in self.store.all() {
            if selected
                .as_ref()
                .is_some_and(|selected| *selected != saved.url)
            {
                continue;
            }
            if let Some(Loaded::Ready(feed)) = loaded.get(&saved.url) {
                let feed_url: Rc<str> = saved.url.into();
                let matching = feed.videos.iter().enumerate().filter(|(_, video)| {
                    query.is_empty()
                        || video.title.to_lowercase().contains(&query)
                        || video.description.to_lowercase().contains(&query)
                });
                entries.extend(matching.map(|(index, _)| Entry {
                    feed_url: Rc::clone(&feed_url),
                    feed: Rc::clone(feed),
                    index,
                }));
            }
        }
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.video().date));
        drop((selected, loaded));

        self.progress.clear();
        while let Some(row) = self.videos.first_child() {
            self.videos.remove(&row);
        }
        self.entries.replace(entries);
        self.shown.set(0);
        self.scrolled.vadjustment().set_value(0.0);
        self.show_more(PAGE_SIZE);
        self.show_status();
    }

    fn show_more(&self, limit: usize) {
        let entries = self.entries.borrow();
        let end = (self.shown.get() + limit).min(entries.len());
        for entry in &entries[self.shown.get()..end] {
            let content = gtk::Box::new(gtk::Orientation::Vertical, 5);
            content.set_margin_top(9);
            content.set_margin_bottom(9);
            content.set_margin_start(12);
            content.set_margin_end(12);
            content.append(&label(&entry.video().title, "heading"));
            content.append(&label(&entry.summary(), "dim-label"));
            content.append(&self.progress.add(&entry.history_id()));
            self.videos.append(&content);
        }
        self.shown.set(end);
        self.videos.set_visible(end > 0);
        self.load_more.set_visible(end < entries.len());
    }

    fn show_status(&self) {
        let selected = self.selected.borrow();
        let feeds: Vec<_> = self
            .store
            .all()
            .into_iter()
            .filter(|feed| {
                selected
                    .as_ref()
                    .is_none_or(|selected| *selected == feed.url)
            })
            .collect();
        if feeds.is_empty() {
            return self.status.set_text(NO_FEEDS);
        }

        let loaded = self.loaded.borrow();
        let mut parts = vec![count(self.entries.borrow().len())];
        let pending = feeds
            .iter()
            .filter(|feed| {
                !matches!(
                    loaded.get(&feed.url),
                    Some(Loaded::Ready(_) | Loaded::Failed(_))
                )
            })
            .count();
        if pending > 0 {
            parts.push("Loading…".to_owned());
        }
        for feed in &feeds {
            if let Some(Loaded::Failed(error)) = loaded.get(&feed.url) {
                parts.push(format!("Could not load “{}”: {error}", feed.title));
            }
        }
        self.status.set_text(&parts.join(" · "));
    }
}

async fn fetch(url: String) -> Result<Feed, String> {
    gio::spawn_blocking(move || fetch_feed(&url))
        .await
        .map_err(|_| "the feed could not be read".to_owned())?
        .map_err(|error| error.to_string())
}

fn count(videos: usize) -> String {
    match videos {
        0 => "No videos".to_owned(),
        1 => "1 video".to_owned(),
        count => format!("{count} videos"),
    }
}

/// A row whose first child is a column for text.
fn feed_row(title: &str) -> gtk::Box {
    let title = gtk::Label::new(Some(title));
    title.set_xalign(0.0);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    title.set_tooltip_text(Some(&title.text()));
    title.add_css_class("heading");

    let text = gtk::Box::new(gtk::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.append(&title);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_top(9);
    row.set_margin_bottom(9);
    row.set_margin_start(12);
    row.set_margin_end(6);
    row.append(&text);
    row
}
