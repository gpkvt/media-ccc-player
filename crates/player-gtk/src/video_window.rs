//! The window of one video from gronkh.tv or a feed.

use crate::{
    history::WatchHistory,
    playback::{TalkPlayer, format_time},
    player_window,
};
use gtk::prelude::*;
use player_core::gronkh::StreamChapter;
use std::rc::Rc;

pub struct VideoDetails<'a> {
    /// Identifies the video in the watch history.
    pub id: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    /// Plain text. Left out if empty.
    pub description: &'a str,
    /// Streams run for hours, so each chapter can be started.
    pub chapters: &'a [StreamChapter],
    pub url: &'a str,
    pub is_hls: bool,
}

pub fn show(parent: &gtk::Window, details: &VideoDetails, history: &Rc<WatchHistory>) {
    let window = gtk::Window::builder()
        .title(details.title)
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
    content.append(&label(details.title, "title-1"));
    content.append(&label(details.subtitle, "dim-label"));

    let video = gtk::Video::new();
    video.set_visible(false);
    let player = TalkPlayer::new(video.clone(), Rc::clone(history), details.id.to_owned());
    let play = {
        let player = Rc::clone(&player);
        let url = details.url.to_owned();
        let is_hls = details.is_hls;
        move |start_ms| {
            if is_hls {
                player.play_hls(&url, start_ms);
            } else {
                player.play(&url, start_ms);
            }
        }
    };

    if !details.chapters.is_empty() {
        content.append(&label("Chapters", "title-3"));
        content.append(&chapter_list(details.chapters, play.clone()));
    }
    if !details.description.is_empty() {
        let description = gtk::Label::new(Some(details.description));
        description.set_xalign(0.0);
        description.set_wrap(true);
        description.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        description.set_selectable(true);
        content.append(&description);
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
    // Otherwise the description gets the focus, which selects all of its text.
    if let Some(play) = controls.first_child() {
        play.grab_focus();
    }
    window.present();
}

fn chapter_list(chapters: &[StreamChapter], play: impl Fn(u64) + 'static) -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    for chapter in chapters {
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
        list.append(&row);
    }

    let starts: Vec<u64> = chapters
        .iter()
        .map(|chapter| chapter.start_seconds * 1_000)
        .collect();
    list.connect_row_activated(move |_, row| {
        if let Some(start_ms) = starts.get(row.index() as usize) {
            play(*start_ms);
        }
    });
    list
}

pub fn label(text: &str, css_class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class(css_class);
    label
}
