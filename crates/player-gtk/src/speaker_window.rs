//! The profile of a speaker, with their talks at all congresses.

use crate::{history::WatchHistory, show_event_window};
use gtk::{gio, glib, prelude::*};
use player_core::{
    Fahrplan, MediaCatalogue, MediaClient,
    contributions::{Source, fetch_contributions},
};
use std::rc::Rc;

/// The talks of the speaker at one congress.
struct CongressTalks {
    label: String,
    schedule: Fahrplan,
    media: Option<MediaCatalogue>,
    events: Vec<usize>,
}

struct Elsewhere {
    congresses: Vec<CongressTalks>,
    /// Every congress could be searched.
    complete: bool,
}

pub fn show(
    parent: &gtk::Window,
    fahrplan: &Fahrplan,
    media: Option<&MediaCatalogue>,
    speaker_guid: &str,
    speaker_name: &str,
    history: &Rc<WatchHistory>,
) {
    let window = gtk::Window::builder()
        .title(speaker_name)
        .default_width(720)
        .default_height(600)
        .transient_for(parent)
        .modal(false)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(16);
    root.set_margin_end(16);
    root.append(&label(speaker_name, "title-1"));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_end(8);

    if let Some(person) = fahrplan
        .schedule
        .persons
        .iter()
        .find(|person| person.guid == speaker_guid)
        && let Some(biography) = person.biography.as_deref()
        && !biography.is_empty()
    {
        content.append(&label("Biography", "title-3"));
        let biography_label = gtk::Label::new(Some(biography));
        biography_label.set_xalign(0.0);
        biography_label.set_wrap(true);
        biography_label.set_selectable(true);
        content.append(&biography_label);
    }

    let status = label("Searching other congresses…", "dim-label");

    content.append(&label("Talks and contributions", "title-3"));
    let events = fahrplan.schedule.events.iter().enumerate();
    let here = CongressTalks {
        label: String::new(),
        schedule: fahrplan.clone(),
        media: media.cloned(),
        events: events
            .filter(|(_, event)| {
                event
                    .participants
                    .iter()
                    .any(|participant| participant.guid.as_deref() == Some(speaker_guid))
            })
            .map(|(index, _)| index)
            .collect(),
    };
    content.append(&talk_list(here, &window, &status, history));

    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();
    root.append(&scrolled);
    root.append(&status);

    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.downgrade();
    close.connect_clicked(move |_| {
        if let Some(window) = close_window.upgrade() {
            window.close();
        }
    });
    root.append(&close);

    window.set_child(Some(&root));
    window.present();

    let schedule = fahrplan.clone();
    let guid = speaker_guid.to_owned();
    let history = Rc::clone(history);
    let window = window.downgrade();
    glib::spawn_future_local(async move {
        let found = gio::spawn_blocking(move || search_elsewhere(&schedule, &guid)).await;
        let Some(window) = window.upgrade() else {
            return;
        };
        let found = match found {
            Ok(Ok(found)) => found,
            Ok(Err(error)) => {
                status.set_text(&format!("Could not search other congresses: {error}"));
                return;
            }
            Err(_) => {
                status.set_text("Could not search other congresses");
                return;
            }
        };

        status.set_text(match (found.complete, found.congresses.is_empty()) {
            (false, _) => "Some congresses could not be searched.",
            (true, true) => "No talks found at other congresses.",
            (true, false) => "",
        });
        for congress in found.congresses {
            content.append(&label(&congress.label, "title-4"));
            content.append(&talk_list(congress, &window, &status, &history));
        }
    });
}

/// Downloads the schedules, so it must not run on the main thread.
fn search_elsewhere(current: &Fahrplan, guid: &str) -> Result<Elsewhere, String> {
    let client = MediaClient::new();
    let archive: Vec<_> = client
        .fetch_conferences()
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter(|conference| conference.is_congress())
        .collect();
    let sources: Vec<_> = archive
        .iter()
        .map(|conference| Source {
            acronym: conference.acronym.clone(),
            schedule_urls: conference.schedule_url_candidates(),
        })
        .collect();
    let found = fetch_contributions(current, guid, &sources);

    let congresses = std::thread::scope(|scope| {
        let workers: Vec<_> = found
            .congresses
            .into_iter()
            .map(|contribution| {
                let client = &client;
                let conference = archive
                    .iter()
                    .find(|conference| conference.acronym == contribution.acronym);
                let label = conference.map(|conference| conference.display_label());
                scope.spawn(move || {
                    let mut schedule = Fahrplan::clone(&contribution.schedule);
                    let media = client.fetch_conference(&contribution.acronym).ok();
                    if let Some(media) = &media {
                        schedule.add_recordings(media);
                    }
                    CongressTalks {
                        label: label.unwrap_or(contribution.acronym),
                        schedule,
                        media: media.map(|conference| MediaCatalogue {
                            conference,
                            ..MediaCatalogue::default()
                        }),
                        events: contribution.events,
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .collect()
    });

    Ok(Elsewhere {
        congresses,
        complete: found.complete,
    })
}

fn talk_list(
    congress: CongressTalks,
    window: &gtk::Window,
    status: &gtk::Label,
    history: &Rc<WatchHistory>,
) -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    for index in &congress.events {
        let title = gtk::Label::new(Some(&congress.schedule.schedule.events[*index].title));
        title.set_xalign(0.0);
        title.set_wrap(true);
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&title));
        list.append(&row);
    }

    let congress = Rc::new(congress);
    let window = window.downgrade();
    let status = status.clone();
    let history = Rc::clone(history);
    list.connect_row_activated(move |_, row| {
        let Some(&index) = congress.events.get(row.index() as usize) else {
            return;
        };
        let congress = Rc::clone(&congress);
        let window = window.clone();
        let status = status.clone();
        let history = Rc::clone(&history);
        glib::spawn_future_local(async move {
            open_talk(&congress, index, &window, &status, &history).await;
        });
    });
    list
}

/// Loads the recordings of a talk first, unless they are known.
async fn open_talk(
    congress: &CongressTalks,
    index: usize,
    window: &glib::WeakRef<gtk::Window>,
    status: &gtk::Label,
    history: &Rc<WatchHistory>,
) {
    let media = congress.media.as_ref();
    let guid = congress.schedule.schedule.events[index].guid.as_deref();
    let known = guid.and_then(|guid| media?.event_by_guid(guid)).cloned();
    let released = guid.filter(|guid| {
        media.is_some_and(|media| {
            let events = &media.conference.events;
            events
                .iter()
                .any(|event| event.guid.as_deref() == Some(guid))
        })
    });

    let event = match (known, released.map(str::to_owned)) {
        (None, Some(guid)) => {
            status.set_text("Loading the recordings…");
            let fetched =
                gio::spawn_blocking(move || MediaClient::new().fetch_event_by_guid(&guid)).await;
            match fetched {
                Ok(Ok(event)) => {
                    status.set_text("");
                    Some(event)
                }
                _ => {
                    status.set_text("Could not load the recordings of this talk.");
                    return;
                }
            }
        }
        (known, _) => known,
    };

    if let Some(window) = window.upgrade() {
        show_event_window(
            &window,
            &congress.schedule,
            index,
            event.as_ref(),
            media,
            history,
        );
    }
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class(class);
    label
}
