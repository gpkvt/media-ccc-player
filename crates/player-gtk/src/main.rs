mod history;
mod playback;
mod progress;

use gtk::prelude::*;
use history::WatchHistory;
use playback::{TalkPlayer, format_time};
use player_core::{
    ConferenceSummary, Fahrplan, MediaCatalogue, MediaClient, MediaEvent, MediaRecording,
};
use progress::ProgressBars;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

type ScheduleResult = Arc<Mutex<Option<Result<Fahrplan, String>>>>;
type MediaResult = Arc<Mutex<Option<Result<MediaCatalogue, String>>>>;
type ArchiveResult = Arc<Mutex<Option<Result<Vec<ConferenceSummary>, String>>>>;

fn main() -> gtk::glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id("org.gpkvt.MediaCccPlayer")
        .build();

    // Starting the app again opens another window in the same process.
    let history = Rc::new(WatchHistory::load(
        gtk::glib::user_data_dir().join("media-ccc-player/history.json"),
    ));
    app.connect_startup(|_| {
        if let Some(display) = gtk::gdk::Display::default() {
            progress::load_style(&display);
        }
    });
    app.connect_activate(move |app| build_ui(app, &history));
    app.run()
}

fn build_ui(app: &gtk::Application, history: &Rc<WatchHistory>) {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("media.ccc.de")
        .default_width(1200)
        .default_height(820)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let heading = gtk::Label::new(Some("Fahrplan"));
    heading.set_xalign(0.0);
    heading.add_css_class("title-1");
    root.append(&heading);

    let archive_selector = gtk::DropDown::from_strings(&["Loading congress archive…"]);
    root.append(&archive_selector);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search talks, speakers, tracks and rooms"));
    root.append(&search);

    let status = gtk::Label::new(Some("Loading schedule…"));
    status.set_xalign(0.0);
    status.add_css_class("dim-label");
    root.append(&status);

    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Single);
    list.set_activate_on_single_click(true);
    list.add_css_class("boxed-list");
    scrolled.set_child(Some(&list));
    root.append(&scrolled);

    window.set_child(Some(&root));
    window.present();

    let schedule: Rc<RefCell<Option<Fahrplan>>> = Rc::default();
    let media: Rc<RefCell<Option<MediaCatalogue>>> = Rc::default();
    let visible_events: Rc<RefCell<Vec<Option<usize>>>> = Rc::default();
    let progress = ProgressBars::new(history);
    let archive_generation = Rc::new(Cell::new(0_u64));

    let search_schedule = Rc::clone(&schedule);
    let search_media = Rc::clone(&media);
    let search_list = list.clone();
    let search_visible = Rc::clone(&visible_events);
    let search_progress = Rc::clone(&progress);

    search.connect_search_changed(move |entry| {
        if let Some(fahrplan) = search_schedule.borrow().as_ref() {
            render_events(
                &search_list,
                &search_visible,
                &search_progress,
                fahrplan,
                search_media.borrow().as_ref(),
                entry.text().as_str(),
            );
        }
    });

    let activate_schedule = Rc::clone(&schedule);
    let activate_media = Rc::clone(&media);
    let activate_visible = Rc::clone(&visible_events);
    let activate_history = Rc::clone(history);
    let parent = window.clone();

    list.connect_row_activated(move |_, row| {
        let row_index = row.index() as usize;
        let Some(Some(event_index)) = activate_visible.borrow().get(row_index).copied() else {
            return;
        };

        let schedule_ref = activate_schedule.borrow();
        let Some(fahrplan) = schedule_ref.as_ref() else {
            return;
        };

        let Some(event) = fahrplan.schedule.events.get(event_index) else {
            return;
        };

        let media_ref = activate_media.borrow();
        let media_event = event
            .guid
            .as_deref()
            .and_then(|guid| media_ref.as_ref()?.event_by_guid(guid));

        show_event_window(
            parent.upcast_ref(),
            fahrplan,
            event_index,
            media_event,
            media_ref.as_ref(),
            &activate_history,
        );
    });

    let archive_result: ArchiveResult = Arc::new(Mutex::new(None));
    let archive_worker = Arc::clone(&archive_result);
    thread::spawn(move || {
        let fetched = MediaClient::new()
            .fetch_conferences()
            .map_err(|error| error.to_string());
        *archive_worker
            .lock()
            .expect("archive result mutex poisoned") = Some(fetched);
    });

    let archive_selector_poll = archive_selector.clone();
    let archive_status = status.clone();
    let archive_list = list.clone();
    let archive_search = search.clone();
    let archive_schedule = Rc::clone(&schedule);
    let archive_media = Rc::clone(&media);
    let archive_visible = Rc::clone(&visible_events);
    let archive_progress = Rc::clone(&progress);
    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        let fetched = archive_result
            .lock()
            .expect("archive result mutex poisoned")
            .take();
        let Some(fetched) = fetched else {
            return gtk::glib::ControlFlow::Continue;
        };

        match fetched {
            Ok(conferences) => {
                let conferences: Vec<_> = conferences
                    .into_iter()
                    .filter(ConferenceSummary::is_congress)
                    .collect();
                if conferences.is_empty() {
                    archive_status.set_text("The conference archive is empty.");
                    return gtk::glib::ControlFlow::Break;
                }

                let labels: Vec<String> = conferences
                    .iter()
                    .map(ConferenceSummary::display_label)
                    .collect();
                let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                archive_selector_poll.set_model(Some(&gtk::StringList::new(&label_refs)));
                archive_selector_poll.set_selected(u32::MAX);

                let selected_conferences = Rc::new(conferences);
                let selector_conferences = Rc::clone(&selected_conferences);
                let selected_status = archive_status.clone();
                let selected_list = archive_list.clone();
                let selected_search = archive_search.clone();
                let selected_schedule = Rc::clone(&archive_schedule);
                let selected_media = Rc::clone(&archive_media);
                let selected_visible = Rc::clone(&archive_visible);
                let selected_progress = Rc::clone(&archive_progress);
                let selected_generation = Rc::clone(&archive_generation);
                archive_selector_poll.connect_selected_notify(move |selector| {
                    let index = selector.selected() as usize;
                    let Some(conference) = selector_conferences.get(index) else {
                        return;
                    };

                    if selected_schedule.borrow().as_ref().is_some_and(|loaded| {
                        loaded
                            .schedule
                            .conference
                            .acronym
                            .eq_ignore_ascii_case(&conference.acronym)
                    }) {
                        return;
                    }

                    selected_generation.set(selected_generation.get().wrapping_add(1));
                    let request_generation = selected_generation.get();

                    *selected_schedule.borrow_mut() = None;
                    *selected_media.borrow_mut() = None;
                    selected_visible.borrow_mut().clear();
                    while let Some(child) = selected_list.first_child() {
                        selected_list.remove(&child);
                    }

                    load_archive_conference(
                        conference.acronym.clone(),
                        conference.schedule_url_candidates(),
                        ConferenceView {
                            status: selected_status.clone(),
                            list: selected_list.clone(),
                            search: selected_search.clone(),
                            schedule: Rc::clone(&selected_schedule),
                            media: Rc::clone(&selected_media),
                            visible_events: Rc::clone(&selected_visible),
                            progress: Rc::clone(&selected_progress),
                            generation: Rc::clone(&selected_generation),
                            request_generation,
                        },
                    );
                });

                if let Some(current) = archive_schedule.borrow().as_ref() {
                    if let Some(index) = selected_conferences.iter().position(|conference| {
                        conference
                            .acronym
                            .eq_ignore_ascii_case(&current.schedule.conference.acronym)
                    }) {
                        archive_selector_poll.set_selected(index as u32);
                    } else {
                        archive_selector_poll.set_selected(0);
                    }
                } else {
                    archive_selector_poll.set_selected(0);
                }
            }
            Err(error) => {
                archive_status.set_text(&format!("Could not load congress archive: {error}"));
            }
        }

        gtk::glib::ControlFlow::Break
    });
}

/// The widgets and state that one conference selection loads into.
#[derive(Clone)]
struct ConferenceView {
    status: gtk::Label,
    list: gtk::ListBox,
    search: gtk::SearchEntry,
    schedule: Rc<RefCell<Option<Fahrplan>>>,
    media: Rc<RefCell<Option<MediaCatalogue>>>,
    visible_events: Rc<RefCell<Vec<Option<usize>>>>,
    progress: Rc<ProgressBars>,
    generation: Rc<Cell<u64>>,
    request_generation: u64,
}

impl ConferenceView {
    /// A newer selection makes this one's pending results obsolete.
    fn is_stale(&self) -> bool {
        self.generation.get() != self.request_generation
    }

    fn render(&self) {
        if let Some(fahrplan) = self.schedule.borrow().as_ref() {
            render_events(
                &self.list,
                &self.visible_events,
                &self.progress,
                fahrplan,
                self.media.borrow().as_ref(),
                self.search.text().as_str(),
            );
        }
    }
}

fn load_archive_conference(acronym: String, schedule_urls: Vec<String>, view: ConferenceView) {
    view.status
        .set_text(&format!("Loading {acronym} schedule…"));
    let result: ScheduleResult = Arc::new(Mutex::new(None));
    let worker_result = Arc::clone(&result);
    thread::spawn(move || {
        let fetched = Fahrplan::fetch_any(&schedule_urls).map_err(|error| error.to_string());
        *worker_result
            .lock()
            .expect("schedule result mutex poisoned") = Some(fetched);
    });

    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        if view.is_stale() {
            return gtk::glib::ControlFlow::Break;
        }

        let fetched = result
            .lock()
            .expect("schedule result mutex poisoned")
            .take();
        let Some(fetched) = fetched else {
            return gtk::glib::ControlFlow::Continue;
        };

        // Without a usable schedule, the recordings are listed on their own.
        let problem = match fetched {
            Ok(fahrplan) => {
                let problem = fahrplan.problem_for(&acronym);
                if problem.is_none() {
                    view.status.set_text(&format!(
                        "{} · {} sessions · Loading recordings…",
                        fahrplan.schedule.conference.title,
                        fahrplan.schedule.events.len()
                    ));
                    *view.schedule.borrow_mut() = Some(fahrplan);
                    view.render();
                }
                problem
            }
            Err(error) => Some(error),
        };

        if problem.is_some() {
            view.status
                .set_text(&format!("No {acronym} schedule · Loading recordings…"));
        }
        load_recordings(acronym.clone(), problem, view.clone());

        gtk::glib::ControlFlow::Break
    });
}

fn load_recordings(acronym: String, schedule_problem: Option<String>, view: ConferenceView) {
    let result: MediaResult = Arc::new(Mutex::new(None));
    let worker_result = Arc::clone(&result);
    let worker_acronym = acronym.clone();
    thread::spawn(move || {
        let fetched = MediaClient::new()
            .fetch_catalogue(&worker_acronym)
            .map_err(|error| error.to_string());
        *worker_result.lock().expect("media result mutex poisoned") = Some(fetched);
    });

    gtk::glib::timeout_add_local(Duration::from_millis(100), move || {
        if view.is_stale() {
            return gtk::glib::ControlFlow::Break;
        }

        let fetched = result.lock().expect("media result mutex poisoned").take();
        let Some(fetched) = fetched else {
            return gtk::glib::ControlFlow::Continue;
        };

        match fetched {
            Ok(catalogue) => {
                if schedule_problem.is_some() {
                    *view.schedule.borrow_mut() = Some(catalogue.conference.to_fahrplan(&acronym));
                }
                if let Some(fahrplan) = view.schedule.borrow().as_ref() {
                    let available = fahrplan
                        .schedule
                        .events
                        .iter()
                        .filter_map(|event| catalogue.event_by_guid(event.guid.as_deref()?))
                        .filter(|event| event.has_playable_recordings())
                        .count();
                    let sessions = fahrplan.schedule.events.len();
                    let source = if schedule_problem.is_some() {
                        "No schedule available, showing recordings only".to_owned()
                    } else {
                        format!("{sessions} sessions")
                    };
                    view.status.set_text(&format!(
                        "{} · {source} · {available} with VOD · {} media errors",
                        fahrplan.schedule.conference.title,
                        catalogue.failures.len()
                    ));
                }
                *view.media.borrow_mut() = Some(catalogue);
                view.render();
            }
            Err(error) => {
                let text = match &schedule_problem {
                    Some(problem) => {
                        format!("Could not load schedule ({problem}) or recordings ({error})")
                    }
                    None => format!("Media catalogue could not be loaded: {error}"),
                };
                view.status.set_text(&text);
            }
        }

        gtk::glib::ControlFlow::Break
    });
}

fn render_events(
    list: &gtk::ListBox,
    visible_events: &Rc<RefCell<Vec<Option<usize>>>>,
    progress: &ProgressBars,
    fahrplan: &Fahrplan,
    media: Option<&MediaCatalogue>,
    query: &str,
) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    progress.clear();

    let mut indices: Vec<usize> = if query.trim().is_empty() {
        (0..fahrplan.schedule.events.len()).collect()
    } else {
        let matches = fahrplan.search(query);
        matches
            .iter()
            .filter_map(|event| {
                fahrplan
                    .schedule
                    .events
                    .iter()
                    .position(|candidate| std::ptr::eq(candidate, *event))
            })
            .collect()
    };

    indices.sort_by(|a, b| {
        let left = &fahrplan.schedule.events[*a];
        let right = &fahrplan.schedule.events[*b];
        left.start.cmp(&right.start)
    });

    let mut row_events = Vec::new();

    let mut current_day = String::new();

    for index in indices {
        let event = &fahrplan.schedule.events[index];

        let day = event
            .start
            .as_ref()
            .map(|start| start.format("%A · %d.%m.%Y").to_string())
            .unwrap_or_else(|| "Unscheduled".to_owned());

        if day != current_day {
            current_day.clone_from(&day);

            let day_label = gtk::Label::new(Some(&day));
            day_label.set_xalign(0.0);
            day_label.set_margin_top(16);
            day_label.set_margin_bottom(6);
            day_label.add_css_class("title-3");
            list.append(&day_label);
            row_events.push(None);
        }

        let content = gtk::Box::new(gtk::Orientation::Vertical, 5);
        content.set_margin_top(9);
        content.set_margin_bottom(9);
        content.set_margin_start(12);
        content.set_margin_end(12);

        let title = gtk::Label::new(Some(&event.title));
        title.set_xalign(0.0);
        title.set_wrap(true);
        title.add_css_class("heading");
        content.append(&title);

        if let Some(subtitle) = event.subtitle.as_deref().filter(|s| !s.is_empty()) {
            let subtitle_label = gtk::Label::new(Some(subtitle));
            subtitle_label.set_xalign(0.0);
            subtitle_label.set_wrap(true);
            subtitle_label.add_css_class("dim-label");
            content.append(&subtitle_label);
        }

        let mut details = Vec::new();

        if let Some(start) = &event.start {
            let time = match &event.end {
                Some(end) => format!("{}–{}", start.format("%H:%M"), end.format("%H:%M")),
                None => start.format("%H:%M").to_string(),
            };
            details.push(time);
        }

        if let Some(track) = fahrplan.track_name_for_event(event) {
            details.push(format!("Track: {track}"));
        } else if let Some(track) = event.track.as_ref() {
            details.push(format!("Track: {}", track.slug));
        }

        if let Some(room) = fahrplan.room_for_event(event) {
            details.push(format!("Room: {}", room.name));
        } else if let Some(room) = event.room.as_ref()
            && let Some(name) = room.name.as_deref()
        {
            details.push(format!("Room: {name}"));
        }

        if !details.is_empty() {
            let detail_label = gtk::Label::new(Some(&details.join("   ·   ")));
            detail_label.set_xalign(0.0);
            detail_label.set_wrap(true);
            detail_label.add_css_class("dim-label");
            content.append(&detail_label);
        }

        if !event.participants.is_empty() {
            let speakers = event
                .participants
                .iter()
                .map(|person| person.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");

            let speaker_label = gtk::Label::new(Some(&speakers));
            speaker_label.set_xalign(0.0);
            speaker_label.set_wrap(true);
            speaker_label.add_css_class("dim-label");
            content.append(&speaker_label);
        }

        let vod_text = vod_status(event, media);
        let vod_label = gtk::Label::new(Some(vod_text));
        vod_label.set_xalign(0.0);

        if vod_text.starts_with("▶") {
            vod_label.add_css_class("success");
        } else {
            vod_label.add_css_class("dim-label");
        }

        content.append(&vod_label);

        if let Some(guid) = event.guid.as_deref() {
            content.append(&progress.add(guid));
        }

        let row = gtk::ListBoxRow::new();
        row.set_activatable(true);
        row.set_child(Some(&content));
        list.append(&row);
        row_events.push(Some(index));
    }

    *visible_events.borrow_mut() = row_events;
}

fn vod_status(event: &player_core::FahrplanEvent, media: Option<&MediaCatalogue>) -> &'static str {
    let Some(media) = media else {
        return "Checking VOD availability…";
    };

    let Some(guid) = event.guid.as_deref() else {
        return "No released VOD";
    };

    if media
        .event_by_guid(guid)
        .is_some_and(MediaEvent::has_playable_recordings)
    {
        return "▶ VOD available · Select session to play";
    }

    if media
        .failures
        .iter()
        .any(|failure| failure.guid.as_deref() == Some(guid))
    {
        return "VOD lookup failed";
    }

    "No released VOD"
}

fn recording_label(recording: &MediaRecording) -> String {
    let mut parts = Vec::new();

    if let Some(label) = recording.label.as_deref().filter(|s| !s.is_empty()) {
        parts.push(label.to_owned());
    } else if let Some(folder) = recording.folder.as_deref().filter(|s| !s.is_empty()) {
        parts.push(folder.to_owned());
    } else if let Some(mime) = recording.mime_type.as_deref() {
        parts.push(mime.to_owned());
    }

    if let Some(language) = recording.language.as_deref().filter(|s| !s.is_empty()) {
        parts.push(language.to_owned());
    }

    if let (Some(width), Some(height)) = (recording.width, recording.height) {
        parts.push(format!("{width}×{height}"));
    }

    parts.join(" · ")
}

fn show_event_window(
    parent: &gtk::Window,
    fahrplan: &Fahrplan,
    event_index: usize,
    media_event: Option<&MediaEvent>,
    media_catalogue: Option<&MediaCatalogue>,
    history: &Rc<WatchHistory>,
) {
    let Some(event) = fahrplan.schedule.events.get(event_index) else {
        return;
    };

    let schedule = fahrplan.clone();
    let media = media_event.cloned();
    let media_catalogue = media_catalogue.cloned();

    let window = gtk::Window::builder()
        .title(&event.title)
        .default_width(1000)
        .default_height(760)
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

    let title = gtk::Label::new(Some(&event.title));
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.add_css_class("title-1");
    content.append(&title);

    if let Some(subtitle) = event.subtitle.as_deref().filter(|s| !s.is_empty()) {
        let label = gtk::Label::new(Some(subtitle));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.add_css_class("title-3");
        content.append(&label);
    }

    let mut details = Vec::new();

    details.push(fahrplan.schedule.conference.title.clone());

    if let Some(start) = &event.start {
        details.push(start.format("%d.%m.%Y · %H:%M").to_string());
    }

    if let Some(end) = &event.end {
        details.push(format!("until {}", end.format("%H:%M")));
    }

    if let Some(languages) = event
        .languages
        .as_ref()
        .filter(|languages| !languages.is_empty())
    {
        details.push(format!("Languages: {}", languages.join(", ")));
    }

    if let Some(track) = fahrplan.track_name_for_event(event) {
        details.push(format!("Track: {track}"));
    }

    if let Some(room) = fahrplan.room_for_event(event) {
        details.push(format!("Room: {}", room.name));
    }

    if !details.is_empty() {
        let label = gtk::Label::new(Some(&details.join("   ·   ")));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.add_css_class("dim-label");
        content.append(&label);
    }

    if !event.participants.is_empty() {
        let speakers_heading = gtk::Label::new(Some("Speakers"));
        speakers_heading.set_xalign(0.0);
        speakers_heading.add_css_class("title-3");
        content.append(&speakers_heading);
    }

    let speakers = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    speakers.set_homogeneous(false);

    for participant in &event.participants {
        let button = gtk::Button::with_label(&participant.name);
        let speaker_guid = participant.guid.clone();
        let speaker_name = participant.name.clone();
        let speaker_schedule = schedule.clone();
        let speaker_parent = window.clone();
        let speaker_media = media_catalogue.clone();
        let speaker_history = Rc::clone(history);

        button.connect_clicked(move |_| {
            if let Some(guid) = speaker_guid.as_deref() {
                show_speaker_window(
                    speaker_parent.upcast_ref(),
                    &speaker_schedule,
                    speaker_media.as_ref(),
                    guid,
                    &speaker_name,
                    &speaker_history,
                );
            }
        });

        if participant.guid.is_some() {
            speakers.append(&button);
        } else {
            let label = gtk::Label::new(Some(&participant.name));
            speakers.append(&label);
        }
    }

    content.append(&speakers);

    if let Some(text) = event.abstract_text.as_ref().and_then(|text| text.get("en")) {
        let heading = gtk::Label::new(Some("Abstract"));
        heading.set_xalign(0.0);
        heading.add_css_class("title-3");
        content.append(&heading);

        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_selectable(true);
        content.append(&label);
    }

    if let Some(text) = event.description.as_ref().and_then(|text| text.get("en")) {
        let heading = gtk::Label::new(Some("Description"));
        heading.set_xalign(0.0);
        heading.add_css_class("title-3");
        content.append(&heading);

        let label = gtk::Label::new(Some(text));
        label.set_xalign(0.0);
        label.set_wrap(true);
        label.set_selectable(true);
        content.append(&label);
    }

    let recordings: Vec<&MediaRecording> = media
        .as_ref()
        .map(MediaEvent::ranked_recordings)
        .unwrap_or_default();

    let player = gtk::Video::new();
    player.set_hexpand(true);
    player.set_vexpand(true);
    player.set_visible(false);

    if recordings.is_empty() {
        let message = gtk::Label::new(Some(
            "No released playable video or audio recording is available for this session.",
        ));
        message.set_xalign(0.0);
        message.set_wrap(true);
        content.append(&message);
    } else {
        let labels: Vec<String> = recordings.iter().map(|r| recording_label(r)).collect();
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let urls: Vec<String> = recordings
            .iter()
            .filter_map(|recording| recording.recording_url.clone())
            .collect();

        let heading = gtk::Label::new(Some("Available recordings"));
        heading.set_xalign(0.0);
        heading.add_css_class("title-3");
        content.append(&heading);

        let selector = gtk::DropDown::from_strings(&label_refs);
        selector.set_selected(0);
        content.append(&selector);

        let play = gtk::Button::new();
        let start_over = gtk::Button::with_label("Start over");
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.append(&play);
        buttons.append(&start_over);
        content.append(&buttons);

        let guid = event.guid.clone().unwrap_or_default();
        let talk_player = TalkPlayer::new(player.clone(), Rc::clone(history), guid);

        let update_buttons = {
            let talk_player = Rc::downgrade(&talk_player);
            let play = play.clone();
            let start_over = start_over.clone();
            move || {
                let resume_at = talk_player.upgrade().and_then(|player| player.resume_at());
                play.set_label(&match resume_at {
                    Some(position) => format!("▶ Resume at {}", format_time(position)),
                    None => "▶ Play".to_owned(),
                });
                start_over.set_visible(resume_at.is_some());
            }
        };
        update_buttons();
        talk_player.connect_saved(update_buttons);

        let play_selected = {
            let talk_player = Rc::clone(&talk_player);
            let selector = selector.clone();
            let urls = urls.clone();
            move |start_ms| {
                if let Some(url) = urls.get(selector.selected() as usize) {
                    talk_player.play(url, start_ms);
                }
            }
        };

        let resume_selected = play_selected.clone();
        let resume_player = Rc::clone(&talk_player);
        play.connect_clicked(move |_| resume_selected(resume_player.resume_at().unwrap_or(0)));
        start_over.connect_clicked(move |_| play_selected(0));

        let switch_player = Rc::clone(&talk_player);
        selector.connect_selected_notify(move |dropdown| {
            if let Some(url) = urls.get(dropdown.selected() as usize) {
                switch_player.switch_to(url);
            }
        });

        // Quitting the application does not close the talk windows first.
        if let Some(app) = gtk::gio::Application::default() {
            let quit_player = Rc::downgrade(&talk_player);
            app.connect_shutdown(move |_| {
                if let Some(player) = quit_player.upgrade() {
                    player.stop();
                }
            });
        }
        window.connect_unrealize(move |_| talk_player.stop());

        content.append(&player);
    }

    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&content)
        .build();

    root.append(&scrolled);

    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.clone();
    close.connect_clicked(move |_| close_window.close());
    root.append(&close);

    window.set_child(Some(&root));
    window.present();
}

fn show_speaker_window(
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

    let heading = gtk::Label::new(Some(speaker_name));
    heading.set_xalign(0.0);
    heading.add_css_class("title-1");
    root.append(&heading);

    if let Some(person) = fahrplan
        .schedule
        .persons
        .iter()
        .find(|person| person.guid == speaker_guid)
        && let Some(biography) = person.biography.as_deref()
        && !biography.is_empty()
    {
        let biography_heading = gtk::Label::new(Some("Biography"));
        biography_heading.set_xalign(0.0);
        biography_heading.add_css_class("title-3");
        root.append(&biography_heading);

        let biography_label = gtk::Label::new(Some(biography));
        biography_label.set_xalign(0.0);
        biography_label.set_wrap(true);
        biography_label.set_selectable(true);
        root.append(&biography_label);
    }

    let talks_heading = gtk::Label::new(Some("Talks and contributions"));
    talks_heading.set_xalign(0.0);
    talks_heading.add_css_class("title-3");
    root.append(&talks_heading);

    let talks = gtk::ListBox::new();
    talks.add_css_class("boxed-list");

    let event_indices: Vec<usize> = fahrplan
        .schedule
        .events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| {
            event
                .participants
                .iter()
                .any(|participant| participant.guid.as_deref() == Some(speaker_guid))
                .then_some(index)
        })
        .collect();

    for event_index in &event_indices {
        let event = &fahrplan.schedule.events[*event_index];
        let label = gtk::Label::new(Some(&event.title));
        label.set_xalign(0.0);
        label.set_wrap(true);

        let row = gtk::ListBoxRow::new();
        row.set_child(Some(&label));
        row.set_activatable(true);
        talks.append(&row);
    }

    let talk_schedule = fahrplan.clone();
    let talk_media = media.cloned();
    let talk_history = Rc::clone(history);
    let talk_parent = window.clone();
    talks.connect_row_activated(move |_, row| {
        let Some(event_index) = event_indices.get(row.index() as usize).copied() else {
            return;
        };

        let Some(event) = talk_schedule.schedule.events.get(event_index) else {
            return;
        };

        let media_event = event
            .guid
            .as_deref()
            .and_then(|guid| talk_media.as_ref()?.event_by_guid(guid));

        show_event_window(
            talk_parent.upcast_ref(),
            &talk_schedule,
            event_index,
            media_event,
            talk_media.as_ref(),
            &talk_history,
        );
    });

    let scrolled = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .child(&talks)
        .build();
    root.append(&scrolled);

    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.clone();
    close.connect_clicked(move |_| close_window.close());
    root.append(&close);

    window.set_child(Some(&root));
    window.present();
}
