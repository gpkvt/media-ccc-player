//! Kotlin bindings for the Android frontend.
//!
//! This crate only translates `player-core` into flat records that a UI can
//! show. All functions that fetch data block, so call them off the main thread.

use player_core::contributions::{self, Source};
use player_core::gronkh::GronkhClient;
use player_core::{
    ConferenceSummary, Fahrplan, FahrplanEvent, LocalizedText, MediaCatalogue, MediaClient,
    MediaConference, MediaEvent, MediaRecording, MediaRecordingKind, ScheduleMediaCatalogue,
    VodStatus,
};
use std::collections::HashMap;
use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum PlayerError {
    #[error("{reason}")]
    Load { reason: String },
}

impl PlayerError {
    fn load(reason: impl ToString) -> Self {
        Self::Load {
            reason: reason.to_string(),
        }
    }
}

/// An archive entry, before its schedule or recordings are loaded.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Congress {
    pub acronym: String,
    pub title: String,
    pub year: Option<i32>,
    pub schedule_urls: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum Availability {
    /// The archive lists this talk; its recordings load with the details.
    Released,
    NotReleased,
    /// The archive could not be loaded.
    Unknown,
}

/// What a talk card shows.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Talk {
    /// Identifies the talk within its programme.
    pub id: u32,
    /// Identifies the talk everywhere. Use it for recordings and history.
    pub guid: Option<String>,
    pub title: String,
    pub subtitle: Option<String>,
    /// Local time at the congress, such as "11:00–12:00".
    pub time: Option<String>,
    pub room: Option<String>,
    pub track: Option<String>,
    pub speakers: String,
    pub thumbnail_url: Option<String>,
    pub availability: Availability,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct Day {
    pub number: Option<u32>,
    /// ISO date. Absent for sessions without a start time.
    pub date: Option<String>,
    pub talks: Vec<Talk>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct Speaker {
    /// Absent if the source does not identify the speaker beyond a name.
    pub guid: Option<String>,
    pub name: String,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct TalkDetails {
    pub talk: Talk,
    pub date: Option<String>,
    pub languages: Vec<String>,
    pub speakers: Vec<Speaker>,
    pub abstract_text: Option<String>,
    pub description: Option<String>,
    pub poster_url: Option<String>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct SpeakerProfile {
    pub name: String,
    pub biography: Option<String>,
    pub talks: Vec<Talk>,
}

/// The talks of a speaker at other congresses.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Contributions {
    /// In the order of the archive.
    pub congresses: Vec<CongressTalks>,
    /// Every schedule could be searched.
    pub complete: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct CongressTalks {
    pub congress: Congress,
    /// Has the details of `talks`.
    pub programme: Arc<Programme>,
    pub talks: Vec<Talk>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct Recording {
    pub url: String,
    pub mime_type: String,
    pub audio_only: bool,
    pub languages: Vec<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// A stream from gronkh.tv.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Stream {
    pub id: String,
    pub title: String,
    pub episode: Option<String>,
    /// ISO date.
    pub date: Option<String>,
    pub duration_ms: i64,
    pub thumbnail_url: Option<String>,
    pub playlist_url: String,
    pub chapters: Vec<Chapter>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct Chapter {
    pub title: String,
    pub start_ms: i64,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct StreamPage {
    pub streams: Vec<Stream>,
    pub has_more: bool,
}

/// A feed with at least one playable video.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Feed {
    /// The completed address, which identifies the feed.
    pub url: String,
    pub title: String,
    /// Newest first.
    pub videos: Vec<FeedVideo>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct FeedVideo {
    /// Unique within its feed only.
    pub id: String,
    pub title: String,
    /// Seconds since 1970.
    pub published: Option<i64>,
    /// ISO date.
    pub date: Option<String>,
    /// Zero if unknown.
    pub duration_ms: i64,
    /// Plain text.
    pub description: Option<String>,
    pub thumbnail_url: Option<String>,
    pub url: String,
    pub is_hls: bool,
}

/// Fetches the congress archive, newest first.
#[uniffi::export]
pub fn fetch_congresses() -> Result<Vec<Congress>, PlayerError> {
    let conferences = MediaClient::new()
        .fetch_conferences()
        .map_err(PlayerError::load)?;

    Ok(conferences
        .iter()
        .filter(|conference| conference.is_congress())
        .map(congress)
        .collect())
}

/// Fetches a congress. Only failing to load both the schedule and the archive
/// is an error.
#[uniffi::export]
pub fn fetch_programme(congress: Congress) -> Result<Arc<Programme>, PlayerError> {
    let (schedule, media) = std::thread::scope(|scope| {
        let schedule = scope.spawn(|| Fahrplan::fetch_any(&congress.schedule_urls));
        let media = MediaClient::new().fetch_conference(&congress.acronym);
        (schedule.join(), media)
    });
    let schedule = schedule
        .map_err(|_| "schedule loader failed".to_owned())
        .and_then(|result| result.map_err(|error| error.to_string()));

    Programme::new(
        &congress.acronym,
        schedule,
        media.map_err(|error| error.to_string()),
    )
    .map(Arc::new)
}

/// Searches the other `congresses` for talks of a speaker of `programme`.
#[uniffi::export]
pub fn fetch_contributions(
    programme: Arc<Programme>,
    guid: &str,
    congresses: Vec<Congress>,
) -> Contributions {
    let sources: Vec<_> = congresses
        .iter()
        .map(|congress| Source {
            acronym: congress.acronym.clone(),
            schedule_urls: congress.schedule_urls.clone(),
        })
        .collect();
    let found = contributions::fetch_contributions(&programme.schedule, guid, &sources);

    let client = MediaClient::new();
    let talks = std::thread::scope(|scope| {
        let workers: Vec<_> = found
            .congresses
            .into_iter()
            .map(|contribution| {
                let (client, congresses) = (&client, &congresses);
                scope.spawn(move || {
                    let acronym = &contribution.acronym;
                    let media = client
                        .fetch_conference(acronym)
                        .map_err(|error| error.to_string());
                    let schedule = Ok(Fahrplan::clone(&contribution.schedule));
                    let programme = Programme::new(acronym, schedule, media).ok()?;
                    let congress = congresses.iter().find(|c| &c.acronym == acronym)?;
                    Some(CongressTalks {
                        congress: congress.clone(),
                        talks: contribution
                            .events
                            .iter()
                            .map(|&index| {
                                let event = &programme.schedule.schedule.events[index];
                                programme.talk(index as u32, event)
                            })
                            .collect(),
                        programme: Arc::new(programme),
                    })
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok()?)
            .collect()
    });

    Contributions {
        congresses: talks,
        complete: found.complete,
    }
}

/// Fetches the playable recordings of a talk, best variant first. Videos come
/// before audio-only files, whatever their language.
#[uniffi::export]
pub fn fetch_recordings(guid: String) -> Result<Vec<Recording>, PlayerError> {
    let event = MediaClient::new()
        .fetch_event_by_guid(&guid)
        .map_err(PlayerError::load)?;

    Ok(recordings(&event))
}

/// Fetches one page of gronkh.tv streams, counted from 1. An empty query lists
/// all streams, newest first.
#[uniffi::export]
pub fn fetch_streams(query: &str, page: u32) -> Result<StreamPage, PlayerError> {
    let page = GronkhClient::new()
        .fetch_streams(query, page)
        .map_err(PlayerError::load)?;

    Ok(StreamPage {
        streams: page.streams.into_iter().map(stream).collect(),
        has_more: page.has_more,
    })
}

/// Fetches an RSS, Atom or JSON feed. The scheme of its address is optional.
#[uniffi::export]
pub fn fetch_feed(address: &str) -> Result<Feed, PlayerError> {
    let url = player_core::feed::feed_address(address).map_err(PlayerError::load)?;
    let feed = player_core::feed::fetch_feed(&url).map_err(PlayerError::load)?;
    if feed.videos.is_empty() {
        return Err(PlayerError::load("it has no videos that can be played"));
    }

    Ok(Feed {
        url,
        title: feed.title,
        videos: feed.videos.into_iter().map(feed_video).collect(),
    })
}

/// Returns where to resume a talk, or nothing to start from the beginning.
#[uniffi::export]
pub fn resume_position(position_ms: u64, duration_ms: u64) -> Option<u64> {
    player_core::history::resume_position(position_ms, duration_ms)
}

/// A loaded congress.
#[derive(Debug, uniffi::Object)]
pub struct Programme {
    schedule: Fahrplan,
    /// Holds event summaries only. Recordings are fetched for each opened talk.
    media: Option<MediaCatalogue>,
    summaries: HashMap<String, usize>,
    recordings_only: bool,
}

impl Programme {
    fn new(
        acronym: &str,
        schedule: Result<Fahrplan, String>,
        media: Result<MediaConference, String>,
    ) -> Result<Self, PlayerError> {
        let schedule = schedule.and_then(|schedule| match schedule.problem_for(acronym) {
            Some(problem) => Err(problem),
            None => Ok(schedule),
        });

        let (schedule, recordings_only) = match (schedule, &media) {
            (Ok(mut schedule), media) => {
                if let Ok(media) = media {
                    schedule.add_recordings(media);
                }
                (schedule, false)
            }
            (Err(_), Ok(media)) => (media.to_fahrplan(acronym), true),
            (Err(schedule), Err(media)) => {
                return Err(PlayerError::load(format!(
                    "Could not load schedule ({schedule}) or recordings ({media})"
                )));
            }
        };

        let media = media.ok().map(|conference| MediaCatalogue {
            conference,
            ..Default::default()
        });
        let summaries = media
            .iter()
            .flat_map(|media| media.conference.events.iter().enumerate())
            .filter_map(|(index, event)| Some((event.guid.clone()?, index)))
            .collect();

        Ok(Self {
            schedule,
            media,
            summaries,
            recordings_only,
        })
    }

    fn summary(&self, event: &FahrplanEvent) -> Option<&MediaEvent> {
        let index = *self.summaries.get(event.guid.as_deref()?)?;
        self.media.as_ref()?.conference.events.get(index)
    }

    fn availability(&self, event: &FahrplanEvent) -> Availability {
        let Some(media) = &self.media else {
            return Availability::Unknown;
        };

        match ScheduleMediaCatalogue::new(&self.schedule, media)
            .event_for(event)
            .vod_status
        {
            VodStatus::Available | VodStatus::NotLoaded => Availability::Released,
            VodStatus::LoadFailed => Availability::Unknown,
            VodStatus::NotInCatalogue | VodStatus::NoPlayableRecording => Availability::NotReleased,
        }
    }

    fn talks<'a>(&self, events: impl IntoIterator<Item = &'a FahrplanEvent>) -> Vec<Talk> {
        // Events are borrowed from the schedule, so their address identifies them.
        let ids: HashMap<*const FahrplanEvent, u32> = self
            .schedule
            .schedule
            .events
            .iter()
            .zip(0..)
            .map(|(event, id)| (std::ptr::from_ref(event), id))
            .collect();

        events
            .into_iter()
            .filter_map(|event| Some(self.talk(*ids.get(&std::ptr::from_ref(event))?, event)))
            .collect()
    }

    fn talk(&self, id: u32, event: &FahrplanEvent) -> Talk {
        let time = event.start.map(|start| match event.end {
            Some(end) => format!("{}–{}", start.format("%H:%M"), end.format("%H:%M")),
            None => start.format("%H:%M").to_string(),
        });
        let room = self
            .schedule
            .room_for_event(event)
            .map(|room| room.name.clone())
            .or_else(|| event.room.as_ref()?.name.clone());
        let track = self
            .schedule
            .track_name_for_event(event)
            .or_else(|| Some(event.track.as_ref()?.slug.as_str()))
            .map(str::to_owned);
        let speakers: Vec<_> = event
            .participants
            .iter()
            .map(|participant| participant.name.as_str())
            .collect();

        Talk {
            id,
            guid: event.guid.clone(),
            title: event.title.clone(),
            subtitle: text(event.subtitle.as_deref()),
            time,
            room,
            track,
            speakers: speakers.join(", "),
            thumbnail_url: self
                .summary(event)
                .and_then(|summary| text(summary.thumb_url.as_deref())),
            availability: self.availability(event),
        }
    }
}

#[uniffi::export]
impl Programme {
    pub fn title(&self) -> String {
        self.schedule.schedule.conference.title.clone()
    }

    /// The schedule could not be loaded, so only released talks are listed.
    pub fn recordings_only(&self) -> bool {
        self.recordings_only
    }

    /// The archive could not be loaded, so nothing can be played.
    pub fn recordings_unavailable(&self) -> bool {
        self.media.is_none()
    }

    /// Every session, with or without a recording.
    pub fn days(&self) -> Vec<Day> {
        self.schedule
            .sessions_by_day()
            .into_iter()
            .map(|day| Day {
                number: day.index,
                date: day.date.map(|date| date.to_string()),
                talks: self.talks(day.events),
            })
            .collect()
    }

    pub fn search(&self, query: &str) -> Vec<Talk> {
        let mut events = self.schedule.search(query);
        events.sort_by_key(|event| event.start);
        self.talks(events)
    }

    /// `language` is the preferred ISO 639-1 code for translated texts.
    pub fn details(&self, id: u32, language: &str) -> Option<TalkDetails> {
        let event = self.schedule.schedule.events.get(id as usize)?;
        let localized =
            |value: &Option<LocalizedText>| text(value.as_ref().and_then(|t| t.get(language)));
        let persons = &self.schedule.schedule.persons;

        Some(TalkDetails {
            talk: self.talk(id, event),
            date: event.start.map(|start| start.date_naive().to_string()),
            languages: event.languages.clone().unwrap_or_default(),
            speakers: event
                .participants
                .iter()
                .map(|participant| Speaker {
                    guid: participant.guid.clone().filter(|guid| {
                        persons.iter().any(|person| &person.guid == guid)
                            || self.schedule.speaker_events(guid).len() > 1
                    }),
                    name: participant.name.clone(),
                })
                .collect(),
            abstract_text: localized(&event.abstract_text),
            description: localized(&event.description),
            poster_url: self.summary(event).and_then(|summary| {
                text(summary.poster_url.as_deref()).or_else(|| text(summary.thumb_url.as_deref()))
            }),
        })
    }

    pub fn speaker(&self, guid: &str) -> Option<SpeakerProfile> {
        let mut events = self.schedule.speaker_events(guid);
        events.sort_by_key(|event| event.start);
        let person = self
            .schedule
            .schedule
            .persons
            .iter()
            .find(|person| person.guid == guid);
        let name = person.map(|person| person.name.clone()).or_else(|| {
            events
                .iter()
                .flat_map(|event| &event.participants)
                .find(|participant| participant.guid.as_deref() == Some(guid))
                .map(|participant| participant.name.clone())
        })?;

        Some(SpeakerProfile {
            name,
            biography: person.and_then(|person| text(person.biography.as_deref())),
            talks: self.talks(events),
        })
    }
}

fn congress(conference: &ConferenceSummary) -> Congress {
    Congress {
        acronym: conference.acronym.clone(),
        title: conference.display_title().to_owned(),
        year: conference.year(),
        schedule_urls: conference.schedule_url_candidates(),
    }
}

fn stream(stream: player_core::gronkh::Stream) -> Stream {
    Stream {
        id: stream.id,
        title: stream.title,
        episode: stream.episode,
        date: stream.date.map(|date| date.date_naive().to_string()),
        duration_ms: milliseconds(stream.duration_seconds),
        thumbnail_url: text(stream.thumbnail_url.as_deref()),
        playlist_url: stream.playlist_url,
        chapters: stream
            .chapters
            .into_iter()
            .map(|chapter| Chapter {
                title: chapter.title,
                start_ms: milliseconds(chapter.start_seconds),
            })
            .collect(),
    }
}

fn feed_video(video: player_core::feed::FeedVideo) -> FeedVideo {
    FeedVideo {
        id: video.id,
        title: video.title,
        published: video.date.map(|date| date.timestamp()),
        date: video.date.map(|date| date.date_naive().to_string()),
        duration_ms: milliseconds(video.duration_seconds),
        description: text(Some(&video.description)),
        thumbnail_url: video.thumbnail_url,
        url: video.url,
        is_hls: video.is_hls,
    }
}

fn milliseconds(seconds: u64) -> i64 {
    i64::try_from(seconds).unwrap_or(0).saturating_mul(1000)
}

fn recordings(event: &MediaEvent) -> Vec<Recording> {
    let mut recordings: Vec<_> = event
        .ranked_recordings()
        .into_iter()
        .filter_map(recording)
        .collect();
    recordings.sort_by_key(|recording| recording.audio_only);
    recordings
}

fn recording(recording: &MediaRecording) -> Option<Recording> {
    Some(Recording {
        url: recording.recording_url.clone()?,
        mime_type: recording.mime_type.clone()?,
        audio_only: recording.kind() == Some(MediaRecordingKind::Audio),
        languages: recording
            .language_codes()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        width: recording.width.filter(|width| *width > 0),
        height: recording.height.filter(|height| *height > 0),
    })
}

fn text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schedule() -> Result<Fahrplan, String> {
        Ok(Fahrplan::from_json(
            r#"{"schedule": {
                "conference": {"acronym": "40c3", "title": "40C3",
                    "rooms": [{"name": "Saal 1", "guid": "r"}],
                    "tracks": [{"name": "Security", "slug": "sec"}]},
                "persons": [{"guid": "p", "name": "Ada", "biography": " "}],
                "events": [
                    {"title": "Late", "guid": "late", "start": "2026-12-27T13:00:00+01:00",
                     "participants": [{"guid": "p", "name": "Ada"}]},
                    {"title": "Early", "guid": "early",
                     "start": "2026-12-27T11:00:00+01:00", "end": "2026-12-27T12:00:00+01:00",
                     "room": {"guid": "r"}, "track": {"slug": "sec"},
                     "abstract": {"de": "Hallo", "en": "Hello"},
                     "participants": [{"guid": "p", "name": "Ada"}, {"name": "Bob"}]}
                ]
            }}"#,
        )
        .unwrap())
    }

    fn media() -> Result<MediaConference, String> {
        Ok(serde_json::from_str(
            r#"{"title": "40C3", "events": [
                {"guid": "early", "title": "Early", "thumb_url": "https://example.com/t.jpg"}
            ]}"#,
        )
        .unwrap())
    }

    #[test]
    fn lists_every_session_in_order_with_its_availability() {
        let programme = Programme::new("40c3", schedule(), media()).unwrap();
        let days = programme.days();

        assert!(!programme.recordings_only());
        assert_eq!(days.len(), 1);
        let [early, late] = days[0].talks.as_slice() else {
            panic!("expected two talks");
        };

        assert_eq!((early.id, early.title.as_str()), (1, "Early"));
        assert_eq!(early.time.as_deref(), Some("11:00–12:00"));
        assert_eq!(early.room.as_deref(), Some("Saal 1"));
        assert_eq!(early.track.as_deref(), Some("Security"));
        assert_eq!(early.speakers, "Ada, Bob");
        assert!(early.thumbnail_url.is_some());
        assert_eq!(early.availability, Availability::Released);

        assert_eq!((late.id, late.title.as_str()), (0, "Late"));
        assert_eq!(late.availability, Availability::NotReleased);
    }

    #[test]
    fn details_use_the_preferred_language_and_link_known_speakers() {
        let programme = Programme::new("40c3", schedule(), media()).unwrap();
        let details = programme.details(1, "de").unwrap();

        assert_eq!(details.abstract_text.as_deref(), Some("Hallo"));
        assert_eq!(details.speakers[0].guid.as_deref(), Some("p"));
        assert_eq!(details.speakers[1].guid, None);

        let profile = programme.speaker("p").unwrap();
        assert_eq!(profile.biography, None);
        let titles: Vec<_> = profile.talks.iter().map(|talk| &talk.title).collect();
        assert_eq!(titles, ["Early", "Late"]);

        assert!(programme.details(9, "de").is_none());
        assert!(programme.speaker("unknown").is_none());
    }

    #[test]
    fn keeps_working_when_one_source_fails() {
        let only_media = Programme::new("40c3", Err("404".into()), media()).unwrap();
        assert!(only_media.recordings_only());
        assert_eq!(only_media.days()[0].talks.len(), 1);

        let only_schedule = Programme::new("40c3", schedule(), Err("offline".into())).unwrap();
        assert!(only_schedule.recordings_unavailable());
        assert_eq!(
            only_schedule.days()[0].talks[0].availability,
            Availability::Unknown
        );

        let wrong_schedule = Programme::new("39c3", schedule(), media()).unwrap();
        assert!(wrong_schedule.recordings_only());

        assert!(Programme::new("40c3", Err("404".into()), Err("offline".into())).is_err());
    }

    #[test]
    fn recordings_start_with_video_and_exclude_subtitles() {
        let event: MediaEvent = serde_json::from_str(
            r#"{"original_language": "deu", "recordings": [
                {"mime_type": "text/vtt", "recording_url": "https://example.com/a.vtt"},
                {"mime_type": "audio/mpeg", "language": "deu", "recording_url": "https://example.com/a.mp3"},
                {"mime_type": "video/mp4", "language": "deu-eng", "width": 1920, "height": 1080,
                 "recording_url": "https://example.com/a.mp4"}
            ]}"#,
        )
        .unwrap();

        let recordings = recordings(&event);
        let [video, audio] = recordings.as_slice() else {
            panic!("expected two recordings");
        };
        assert!(!video.audio_only);
        assert_eq!(video.languages, ["deu", "eng"]);
        assert!(audio.audio_only);
    }
}
