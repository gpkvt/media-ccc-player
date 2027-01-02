//! Client and data model for the public media.ccc.de VOD API.
//!
//! The Fahrplan remains the canonical session catalogue. Media events are
//! associated with Fahrplan events exclusively through their shared GUID.
//! This module intentionally does not implement livestream or ReLive support.

use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use thiserror::Error;

use crate::fahrplan::{Conference, Fahrplan, FahrplanEvent, LocalizedText, Participant, Schedule};

const API_BASE: &str = "https://api.media.ccc.de/public";

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("media.ccc.de request failed: {0}")]
    Request(#[from] reqwest::Error),

    #[error("media event {0} has no API detail URL")]
    MissingEventUrl(String),

    #[error("Fahrplan event has no GUID")]
    MissingScheduleGuid,

    #[error("invalid media.ccc.de response: {0}")]
    InvalidResponse(String),
}

/// Lightweight entry in the public conference archive.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ConferenceSummary {
    pub acronym: String,
    pub title: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub schedule_url: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub event_last_released_at: Option<String>,
    pub url: Option<String>,
}

impl ConferenceSummary {
    pub fn year(&self) -> Option<i32> {
        let find = |texts: &[&Option<String>]| {
            texts
                .iter()
                .filter_map(|text| text.as_deref())
                .find_map(extract_conference_year)
        };

        // The dates are those of the archive, often of the year after.
        find(&[&self.schedule_url, &self.slug])
            .or_else(|| self.congress_number().and_then(congress_year))
            .or_else(|| {
                find(&[
                    &self.url,
                    &self.created_at,
                    &self.event_last_released_at,
                    &self.updated_at,
                ])
            })
    }

    /// 35 for "35c3", and for what belongs to it, such as "35C3-oio".
    fn congress_number(&self) -> Option<i32> {
        let acronym = self.acronym.to_ascii_lowercase();
        let (number, rest) = acronym.split_once("c3")?;
        if rest.is_empty() || rest.starts_with('-') {
            number.parse().ok()
        } else {
            None
        }
    }

    fn is_main_congress(&self) -> bool {
        self.congress_number().is_some() && !self.acronym.contains('-')
    }

    pub fn is_congress(&self) -> bool {
        self.slug
            .as_deref()
            .is_some_and(|slug| slug.starts_with("congress/"))
            || self.is_main_congress()
    }

    pub fn schedule_url_candidates(&self) -> Vec<String> {
        let mut candidates = Vec::new();

        if let Some(url) = self
            .schedule_url
            .as_deref()
            .filter(|url| !url.trim().is_empty())
        {
            candidates.push(url.to_owned());
        }

        let Some(slug) = self.slug.as_deref() else {
            return candidates;
        };
        let Some(year) = slug
            .strip_prefix("congress/")
            .and_then(|year| year.parse::<i32>().ok())
        else {
            return candidates;
        };

        // No schedules are known before 22C3.
        if year < 2005 {
            return candidates;
        }

        // JSON starts with 30C3. Before that, all schedules are XML.
        if year < 2013 {
            candidates.push(format!(
                "https://fahrplan.events.ccc.de/congress/{year}/Fahrplan/schedule.en.xml"
            ));
            return candidates;
        }

        for url in [
            format!(
                "https://fahrplan.events.ccc.de/congress/{year}/fahrplan/schedules/schedule.json"
            ),
            format!("https://fahrplan.events.ccc.de/congress/{year}/Fahrplan/schedule.json"),
            format!("https://fahrplan.events.ccc.de/congress/{year}/fahrplan/schedule.json"),
            format!("https://fahrplan.events.ccc.de/congress/{year}/schedules/schedule.v2.json"),
            format!("https://fahrplan.events.ccc.de/congress/{year}/schedules/schedule.json"),
            format!(
                "https://fahrplan.events.ccc.de/congress/{year}/fahrplan/schedule/export/schedule.json"
            ),
            format!("https://api.events.ccc.de/congress/{year}/schedule.json"),
        ] {
            if !candidates.contains(&url) {
                candidates.push(url);
            }
        }

        candidates
    }

    pub fn display_title(&self) -> &str {
        self.title
            .as_deref()
            .filter(|title| !title.is_empty())
            .unwrap_or(&self.acronym)
    }

    pub fn display_label(&self) -> String {
        match self.year() {
            Some(year) => format!("{year} · {}", self.display_title()),
            None => self.display_title().to_owned(),
        }
    }
}

/// Congresses are yearly, except for 2020 to 2022, between 36C3 and 37C3.
fn congress_year(number: i32) -> Option<i32> {
    match number {
        1..=36 => Some(1983 + number),
        37..=99 => Some(1986 + number),
        _ => None,
    }
}

fn extract_conference_year(value: &str) -> Option<i32> {
    value
        .as_bytes()
        .windows(4)
        .filter_map(|digits| std::str::from_utf8(digits).ok()?.parse::<i32>().ok())
        .find(|year| (2000..=2099).contains(year))
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MediaConference {
    pub acronym: Option<String>,
    pub title: Option<String>,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub schedule_url: Option<String>,
    pub recordings_url: Option<String>,
    pub url: Option<String>,
    #[serde(default)]
    pub events: Vec<MediaEvent>,
}

/// An event summary from the conference endpoint, or a full event detail
/// response when `recordings` is populated.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MediaEvent {
    pub guid: Option<String>,
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub slug: Option<String>,
    pub link: Option<String>,
    pub description: Option<String>,
    pub original_language: Option<String>,
    #[serde(default)]
    pub persons: Vec<String>,
    pub view_count: Option<u64>,
    pub promoted: Option<bool>,
    pub date: Option<String>,
    pub release_date: Option<String>,
    pub updated_at: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub length: Option<f64>,
    pub duration: Option<f64>,
    pub thumb_url: Option<String>,
    pub poster_url: Option<String>,
    pub timeline_url: Option<String>,
    pub thumbnails_url: Option<String>,
    pub frontend_link: Option<String>,
    /// API detail endpoint, not the direct media file URL.
    pub url: Option<String>,
    pub conference_title: Option<String>,
    pub conference_url: Option<String>,
    #[serde(default)]
    pub recordings: Vec<MediaRecording>,
}

impl MediaEvent {
    /// Returns all playable variants in default preference order.
    /// This orders alternatives; it never removes them.
    pub fn ranked_recordings(&self) -> Vec<&MediaRecording> {
        let mut recordings: Vec<_> = self.playable_recordings().collect();
        recordings.sort_by_key(|r| r.preference_key(self.original_language.as_deref()));
        recordings
    }

    pub fn preferred_recording(&self) -> Option<&MediaRecording> {
        self.ranked_recordings().into_iter().next()
    }

    pub fn recordings_for_language(&self, language: &str) -> Vec<&MediaRecording> {
        self.playable_recordings()
            .filter(|r| r.has_language(language))
            .collect()
    }

    pub fn recordings_of_kind(&self, kind: MediaRecordingKind) -> Vec<&MediaRecording> {
        self.playable_recordings()
            .filter(|r| r.kind() == Some(kind))
            .collect()
    }

    /// Returns only audio and video files that have a direct playback URL.
    /// Subtitle files (for example text/vtt) are deliberately excluded.
    pub fn playable_recordings(&self) -> impl Iterator<Item = &MediaRecording> {
        self.recordings
            .iter()
            .filter(|recording| recording.is_playable())
    }

    pub fn has_playable_recordings(&self) -> bool {
        self.playable_recordings().next().is_some()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MediaRecording {
    pub length: Option<f64>,
    pub mime_type: Option<String>,
    pub language: Option<String>,
    pub filename: Option<String>,
    /// API processing metadata. "new" and "auto" are not release categories.
    pub state: Option<String>,
    pub folder: Option<String>,
    pub high_quality: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub updated_at: Option<String>,
    pub label: Option<String>,
    pub size: Option<f64>,
    pub recording_url: Option<String>,
    pub url: Option<String>,
    pub event_url: Option<String>,
    pub conference_url: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaRecordingKind {
    Video,
    Audio,
}

impl MediaRecording {
    pub fn kind(&self) -> Option<MediaRecordingKind> {
        let mime = self.mime_type.as_deref()?;
        if mime.starts_with("video/") {
            Some(MediaRecordingKind::Video)
        } else if mime.starts_with("audio/") {
            Some(MediaRecordingKind::Audio)
        } else {
            None
        }
    }

    /// Returns language codes carried by this recording.
    /// Compound values such as "deu-eng-fra" are split into components.
    pub fn language_codes(&self) -> Vec<&str> {
        self.language
            .as_deref()
            .map(|s| {
                s.split(['-', '_'])
                    .filter(|part| !part.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn has_language(&self, language: &str) -> bool {
        let wanted = language.trim();
        !wanted.is_empty()
            && self
                .language_codes()
                .iter()
                .any(|code| code.eq_ignore_ascii_case(wanted))
    }

    fn preference_key(&self, original: Option<&str>) -> (u8, u8, u8, u32, u8) {
        let language_rank = match original.filter(|s| !s.trim().is_empty()) {
            Some(lang)
                if self
                    .language
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(lang)) =>
            {
                0
            }
            Some(lang) if self.has_language(lang) => 1,
            Some(_) => 2,
            None => 0,
        };

        let kind_rank = match self.kind() {
            Some(MediaRecordingKind::Video) => 0,
            Some(MediaRecordingKind::Audio) => 1,
            None => 2,
        };

        // Prefer widely supported MP4, then WebM, then AV1.
        let format_rank = match self.mime_type.as_deref() {
            Some("video/mp4") => 0,
            Some("video/webm") => 1,
            Some(mime) if mime.starts_with("video/webm;codecs=av01") => 2,
            Some("audio/mpeg") => 0,
            Some("audio/opus") => 1,
            _ => 3,
        };

        let resolution_rank =
            u32::MAX.saturating_sub(self.width.unwrap_or(0).max(self.height.unwrap_or(0)));
        let quality_rank = if self.high_quality == Some(true) {
            0
        } else {
            1
        };

        (
            language_rank,
            kind_rank,
            format_rank,
            resolution_rank,
            quality_rank,
        )
    }

    pub fn is_playable(&self) -> bool {
        let has_media_type = self
            .mime_type
            .as_deref()
            .is_some_and(|mime| mime.starts_with("video/") || mime.starts_with("audio/"));

        has_media_type
            && self
                .recording_url
                .as_deref()
                .is_some_and(|url| !url.is_empty())
    }
}

impl MediaConference {
    /// Builds a substitute Fahrplan from the published recordings, for
    /// conferences whose schedule cannot be loaded.
    ///
    /// It lists only released talks and has no rooms, tracks or speaker GUIDs.
    pub fn to_fahrplan(&self, acronym: &str) -> Fahrplan {
        let events = self.events.iter().map(MediaEvent::to_schedule_event);

        Fahrplan {
            schedule: Schedule {
                conference: Conference {
                    acronym: acronym.to_owned(),
                    title: self.title.clone().unwrap_or_else(|| acronym.to_owned()),
                    days: Vec::new(),
                    rooms: Vec::new(),
                    tracks: Vec::new(),
                },
                events: events.collect(),
                persons: Vec::new(),
                version: None,
                state: None,
            },
        }
    }
}

impl MediaEvent {
    pub(crate) fn to_schedule_event(&self) -> FahrplanEvent {
        let start = self
            .date
            .as_deref()
            .and_then(|date| chrono::DateTime::parse_from_rfc3339(date).ok());
        let end = start
            .zip(self.duration.or(self.length))
            .map(|(start, seconds)| start + chrono::Duration::seconds(seconds as i64));

        FahrplanEvent {
            event_type: String::new(),
            guid: self.guid.clone(),
            number: None,
            start,
            end,
            title: self
                .title
                .clone()
                .unwrap_or_else(|| "Untitled recording".to_owned()),
            subtitle: self.subtitle.clone(),
            abstract_text: None,
            description: self.description.clone().map(LocalizedText::Text),
            participants: self
                .persons
                .iter()
                .map(|name| Participant {
                    guid: None,
                    name: name.clone(),
                    role: String::new(),
                })
                .collect(),
            room: None,
            track: None,
            languages: self
                .original_language
                .clone()
                .map(|language| vec![language]),
            flags: Vec::new(),
            state: None,
            url: self.link.clone(),
            meta: serde_json::Value::Null,
        }
    }
}

/// A successfully loaded media catalogue.
///
/// The conference retains its lightweight event summaries. Detailed event
/// records are indexed separately by GUID.
type MediaFetchResult = (Option<String>, Result<MediaEvent, String>);

#[derive(Clone, Debug, Default)]
pub struct MediaCatalogue {
    pub conference: MediaConference,
    pub events: HashMap<String, MediaEvent>,
    pub failures: Vec<MediaLoadFailure>,
}

#[derive(Clone, Debug)]
pub struct MediaLoadFailure {
    pub guid: Option<String>,
    pub message: String,
}

impl MediaCatalogue {
    pub fn event_by_guid(&self, guid: &str) -> Option<&MediaEvent> {
        self.events.get(guid)
    }

    /// Looks up a detailed VOD using the canonical Fahrplan GUID.
    pub fn event_for_schedule_event(&self, schedule_event: &FahrplanEvent) -> Option<&MediaEvent> {
        self.event_by_guid(schedule_event.guid.as_deref()?)
    }
}

fn parse_conference_archive(
    value: serde_json::Value,
) -> Result<Vec<ConferenceSummary>, MediaError> {
    let entries = value
        .as_array()
        .or_else(|| {
            value
                .get("conferences")
                .and_then(serde_json::Value::as_array)
        })
        .ok_or_else(|| {
            MediaError::InvalidResponse("conference archive response is not an array".to_owned())
        })?;

    let mut conferences: Vec<ConferenceSummary> = entries
        .iter()
        .cloned()
        .map(serde_json::from_value)
        .collect::<Result<_, _>>()
        .map_err(|error| MediaError::InvalidResponse(error.to_string()))?;

    conferences.sort_by(|left, right| {
        let left_date = left
            .event_last_released_at
            .as_deref()
            .or(left.updated_at.as_deref())
            .or(left.created_at.as_deref())
            .unwrap_or("");
        let right_date = right
            .event_last_released_at
            .as_deref()
            .or(right.updated_at.as_deref())
            .or(right.created_at.as_deref())
            .unwrap_or("");
        right
            .year()
            .cmp(&left.year())
            .then_with(|| right.is_main_congress().cmp(&left.is_main_congress()))
            .then_with(|| right_date.cmp(left_date))
            .then_with(|| right.acronym.cmp(&left.acronym))
    });

    Ok(conferences)
}

const DEFAULT_MEDIA_CONCURRENCY: usize = 6;

#[derive(Clone, Debug, Default)]
pub struct MediaClient {
    http: Client,
}

impl MediaClient {
    pub fn new() -> Self {
        Self {
            http: Client::new(),
        }
    }

    /// Fetches the lightweight conference archive, including conferences
    /// that do not have recordings yet. No event or recording details are loaded.
    pub fn fetch_conferences(&self) -> Result<Vec<ConferenceSummary>, MediaError> {
        let value: serde_json::Value = self
            .http
            .get(format!("{API_BASE}/conferences"))
            .query(&[("include_empty", "true")])
            .send()?
            .error_for_status()?
            .json()?;

        parse_conference_archive(value)
    }

    /// Fetches the public conference catalogue, including event summaries.
    ///
    /// Example acronym: "40c3".
    pub fn fetch_conference(&self, acronym: &str) -> Result<MediaConference, MediaError> {
        let url = format!("{API_BASE}/conferences/{acronym}");
        Ok(self.http.get(url).send()?.error_for_status()?.json()?)
    }

    /// Fetches a conference and all event details, using a bounded worker pool.
    ///
    /// Individual detail failures are retained in `MediaCatalogue::failures`;
    /// they do not prevent other event details from loading.
    pub fn fetch_catalogue(&self, acronym: &str) -> Result<MediaCatalogue, MediaError> {
        self.fetch_catalogue_with_limit(acronym, DEFAULT_MEDIA_CONCURRENCY)
    }

    /// Like `fetch_catalogue`, with an explicit maximum number of concurrent
    /// detail requests. A limit of zero is treated as one.
    pub fn fetch_catalogue_with_limit(
        &self,
        acronym: &str,
        max_concurrent: usize,
    ) -> Result<MediaCatalogue, MediaError> {
        let conference = self.fetch_conference(acronym)?;
        let summaries = &conference.events;
        let next = AtomicUsize::new(0);
        let results: Mutex<Vec<MediaFetchResult>> = Mutex::new(Vec::with_capacity(summaries.len()));

        let worker_count = max_concurrent.max(1).min(summaries.len().max(1));

        thread::scope(|scope| {
            for _ in 0..worker_count {
                scope.spawn(|| {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(summary) = summaries.get(index) else {
                            break;
                        };

                        let guid = summary.guid.clone();

                        let result = if guid.is_none() {
                            Err("event summary has no GUID".to_owned())
                        } else {
                            self.fetch_event(summary)
                                .map_err(|error| error.to_string())
                                .and_then(|detail| {
                                    if detail.guid.as_deref().is_some_and(|detail_guid| {
                                        Some(detail_guid) != guid.as_deref()
                                    }) {
                                        Err("event detail GUID does not match summary".to_owned())
                                    } else {
                                        Ok(detail)
                                    }
                                })
                        };

                        results.lock().unwrap().push((guid, result));
                    }
                });
            }
        });

        let mut catalogue = MediaCatalogue {
            conference,
            events: HashMap::new(),
            failures: Vec::new(),
        };

        let results = results
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        for (guid, result) in results {
            match result {
                Ok(detail) => {
                    if let Some(guid) = guid {
                        catalogue.events.insert(guid, detail);
                    }
                }
                Err(message) => catalogue.failures.push(MediaLoadFailure { guid, message }),
            }
        }

        catalogue.failures.sort_by(|a, b| a.guid.cmp(&b.guid));
        Ok(catalogue)
    }

    /// Fetches full event details and its recording variants.
    pub fn fetch_event(&self, summary: &MediaEvent) -> Result<MediaEvent, MediaError> {
        let url = summary.url.as_deref().ok_or_else(|| {
            MediaError::MissingEventUrl(summary.guid.clone().unwrap_or_else(|| "<unknown>".into()))
        })?;

        Ok(self.http.get(url).send()?.error_for_status()?.json()?)
    }

    /// Fetches full event details directly by media.ccc.de event GUID.
    pub fn fetch_event_by_guid(&self, guid: &str) -> Result<MediaEvent, MediaError> {
        let url = format!("{API_BASE}/events/{guid}");
        Ok(self.http.get(url).send()?.error_for_status()?.json()?)
    }

    /// Finds the media event for a Fahrplan event using its GUID.
    ///
    /// No title, slug, or fuzzy matching is performed.
    pub fn find_event_for_schedule_event<'a>(
        &self,
        conference: &'a MediaConference,
        schedule_event: &FahrplanEvent,
    ) -> Option<&'a MediaEvent> {
        let guid = schedule_event.guid.as_deref()?;

        conference
            .events
            .iter()
            .find(|media_event| media_event.guid.as_deref() == Some(guid))
    }

    /// Fetches the detailed VOD record associated with a Fahrplan event.
    ///
    /// Returns `None` when there is no GUID match or the event has no
    /// playable audio/video recording. The caller should still display the
    /// Fahrplan event in the schedule.
    pub fn fetch_vod_for_schedule_event(
        &self,
        conference: &MediaConference,
        schedule_event: &FahrplanEvent,
    ) -> Result<Option<MediaEvent>, MediaError> {
        if schedule_event.guid.is_none() {
            return Ok(None);
        }

        let Some(summary) = self.find_event_for_schedule_event(conference, schedule_event) else {
            return Ok(None);
        };

        let detail = self.fetch_event(summary)?;

        if detail.has_playable_recordings() {
            Ok(Some(detail))
        } else {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_archive_with_empty_conferences_and_sorts_newest_first() {
        let value = serde_json::json!([
            {
                "acronym": "older",
                "title": "Older conference",
                "event_last_released_at": "2024-01-01T12:00:00Z",
                "schedule_url": "https://fahrplan.example/older/schedule.v2.json"
            },
            {
                "acronym": "newer",
                "title": "Newer conference",
                "event_last_released_at": "2026-01-01T12:00:00Z",
                "schedule_url": "https://fahrplan.example/newer/schedule.v2.json"
            },
            {
                "acronym": "empty",
                "title": "Conference without recordings",
                "schedule_url": "https://fahrplan.example/empty/schedule.v2.json"
            }
        ]);

        let conferences = parse_conference_archive(value).unwrap();

        assert_eq!(conferences.len(), 3);
        assert_eq!(conferences[0].acronym, "newer");
        assert_eq!(conferences[1].acronym, "older");
        assert_eq!(conferences[2].acronym, "empty");
        assert_eq!(
            conferences[2].display_title(),
            "Conference without recordings"
        );
    }

    #[test]
    fn derives_conference_year_from_schedule_url() {
        let from_url = ConferenceSummary {
            acronym: "special-event".to_owned(),
            schedule_url: Some(
                "https://fahrplan.events.ccc.de/congress/2025/fahrplan/schedule.json".to_owned(),
            ),
            ..ConferenceSummary::default()
        };
        assert_eq!(from_url.year(), Some(2025));
        assert_eq!(from_url.display_label(), "2025 · special-event");
    }

    #[test]
    fn derives_the_year_of_a_part_of_a_congress_from_its_number() {
        let year = |acronym: &str| {
            ConferenceSummary {
                acronym: acronym.to_owned(),
                event_last_released_at: Some("2021-12-01T00:00:00+01:00".to_owned()),
                ..ConferenceSummary::default()
            }
            .year()
        };
        assert_eq!(year("17c3"), Some(2000));
        assert_eq!(year("35C3-oio"), Some(2018));
        assert_eq!(year("36c3"), Some(2019));
        assert_eq!(year("37c3-meta"), Some(2023));
        assert_eq!(year("rc3-2021"), Some(2021));
        assert_eq!(year("c3voc"), Some(2021));
    }

    #[test]
    fn lists_a_congress_before_its_parts() {
        let archive = parse_conference_archive(serde_json::json!({"conferences": [
            {"acronym": "35C3-oio", "slug": "congress/35C3/oio",
             "event_last_released_at": "2019-12-01"},
            {"acronym": "35c3", "slug": "congress/2018",
             "event_last_released_at": "2019-01-25"},
            {"acronym": "36c3", "slug": "congress/2019",
             "event_last_released_at": "2021-01-26"}
        ]}))
        .unwrap();
        let acronyms: Vec<_> = archive.iter().map(|entry| &entry.acronym).collect();
        assert_eq!(acronyms, ["36c3", "35c3", "35C3-oio"]);
    }

    #[test]
    fn identifies_congresses_without_including_other_conferences() {
        let congress = ConferenceSummary {
            acronym: "39c3".to_owned(),
            ..ConferenceSummary::default()
        };
        let other = ConferenceSummary {
            acronym: "datengarten".to_owned(),
            slug: Some("events/datengarten".to_owned()),
            ..ConferenceSummary::default()
        };

        assert!(congress.is_congress());
        assert!(!other.is_congress());
    }

    #[test]
    fn uses_official_congress_schedule_fallbacks_when_api_url_is_empty() {
        let conference = ConferenceSummary {
            acronym: "39c3".to_owned(),
            schedule_url: Some(String::new()),
            slug: Some("congress/2025".to_owned()),
            event_last_released_at: Some("2026-02-03T00:00:00+01:00".to_owned()),
            updated_at: Some("2026-12-27T15:02:04+01:00".to_owned()),
            ..ConferenceSummary::default()
        };

        assert_eq!(conference.year(), Some(2025));
        assert_eq!(
            conference.schedule_url_candidates(),
            vec![
                "https://fahrplan.events.ccc.de/congress/2025/fahrplan/schedules/schedule.json",
                "https://fahrplan.events.ccc.de/congress/2025/Fahrplan/schedule.json",
                "https://fahrplan.events.ccc.de/congress/2025/fahrplan/schedule.json",
                "https://fahrplan.events.ccc.de/congress/2025/schedules/schedule.v2.json",
                "https://fahrplan.events.ccc.de/congress/2025/schedules/schedule.json",
                "https://fahrplan.events.ccc.de/congress/2025/fahrplan/schedule/export/schedule.json",
                "https://api.events.ccc.de/congress/2025/schedule.json",
            ]
        );
    }

    #[test]
    fn uses_the_xml_schedule_before_30c3() {
        let conference = ConferenceSummary {
            slug: Some("congress/2012".to_owned()),
            ..ConferenceSummary::default()
        };

        assert_eq!(
            conference.schedule_url_candidates(),
            ["https://fahrplan.events.ccc.de/congress/2012/Fahrplan/schedule.en.xml"]
        );
    }

    #[test]
    fn parses_wrapped_conference_archive_response() {
        let value = serde_json::json!({
            "conferences": [
                {"acronym": "40c3", "title": "40th Chaos Communication Congress"}
            ]
        });

        let conferences = parse_conference_archive(value).unwrap();

        assert_eq!(conferences.len(), 1);
        assert_eq!(conferences[0].acronym, "40c3");
    }

    #[test]
    fn parses_media_event_and_recording_variants() {
        let json = r#"
        {
          "guid": "68732111-cb3b-58b7-93d1-e5cfa3812bd5",
          "title": "DIE WELT IST EINE PUDEL",
          "persons": ["Speaker One"],
          "recordings": [
            {
              "mime_type": "video/mp4",
              "language": "deu",
              "folder": "h264-hd",
              "state": "new",
              "recording_url": "https://cdn.example/video.mp4"
            },
            {
              "mime_type": "audio/opus",
              "language": "deu",
              "folder": "opus",
              "state": "auto",
              "recording_url": "https://cdn.example/audio.opus"
            },
            {
              "mime_type": "text/vtt",
              "language": "eng",
              "recording_url": "https://cdn.example/subtitles.vtt"
            }
          ]
        }
        "#;

        let event: MediaEvent = serde_json::from_str(json).unwrap();

        assert_eq!(
            event.guid.as_deref(),
            Some("68732111-cb3b-58b7-93d1-e5cfa3812bd5")
        );
        assert_eq!(event.recordings.len(), 3);
        assert_eq!(event.playable_recordings().count(), 2);
        assert!(event.has_playable_recordings());
    }

    #[test]
    fn does_not_treat_processing_state_as_release_category() {
        let recording = MediaRecording {
            mime_type: Some("video/mp4".into()),
            recording_url: Some("https://cdn.example/video.mp4".into()),
            state: Some("new".into()),
            ..Default::default()
        };

        assert!(recording.is_playable());

        let automatic = MediaRecording {
            state: Some("auto".into()),
            ..recording.clone()
        };

        assert!(automatic.is_playable());
    }

    #[test]
    fn ranks_original_language_and_keeps_all_variants() {
        let event: MediaEvent = serde_json::from_str(r#"
        {
          "original_language": "deu",
          "recordings": [
            {"mime_type":"audio/mpeg","language":"deu","recording_url":"https://x/original.mp3"},
            {"mime_type":"video/mp4","language":"eng","width":1920,"height":1080,"recording_url":"https://x/translated.mp4"},
            {"mime_type":"video/webm;codecs=av01","language":"deu","width":1920,"height":1080,"recording_url":"https://x/av1.webm"},
            {"mime_type":"video/mp4","language":"deu","width":1280,"height":720,"recording_url":"https://x/hd.mp4"},
            {"mime_type":"audio/opus","language":"eng-deu-fra","recording_url":"https://x/multi.opus"}
          ]
        }
        "#).unwrap();

        let ranked = event.ranked_recordings();
        assert_eq!(ranked.len(), 5);
        assert_eq!(ranked[0].recording_url.as_deref(), Some("https://x/hd.mp4"));
        assert_eq!(
            ranked[1].recording_url.as_deref(),
            Some("https://x/av1.webm")
        );
        assert_eq!(
            ranked[2].recording_url.as_deref(),
            Some("https://x/original.mp3")
        );
        assert_eq!(
            ranked[3].recording_url.as_deref(),
            Some("https://x/multi.opus")
        );
        assert_eq!(
            ranked[4].recording_url.as_deref(),
            Some("https://x/translated.mp4")
        );
        assert_eq!(
            event
                .preferred_recording()
                .unwrap()
                .recording_url
                .as_deref(),
            Some("https://x/hd.mp4")
        );
    }

    #[test]
    fn filters_recordings_by_language_and_kind() {
        let event: MediaEvent = serde_json::from_str(r#"
        {
          "recordings": [
            {"mime_type":"video/mp4","language":"deu","recording_url":"https://x/de.mp4"},
            {"mime_type":"audio/opus","language":"eng-deu-fra","recording_url":"https://x/multi.opus"},
            {"mime_type":"audio/mpeg","language":"eng","recording_url":"https://x/en.mp3"}
          ]
        }
        "#).unwrap();

        assert_eq!(event.recordings_for_language("deu").len(), 2);
        assert_eq!(event.recordings_of_kind(MediaRecordingKind::Video).len(), 1);
        assert_eq!(event.recordings_of_kind(MediaRecordingKind::Audio).len(), 2);
        assert!(event.recordings[1].has_language("fra"));
    }

    #[test]
    fn builds_a_searchable_fahrplan_from_recordings() {
        let conference: MediaConference = serde_json::from_str(
            r#"{
              "title": "38C3",
              "events": [{
                "guid": "A",
                "title": "Recorded talk",
                "date": "2024-12-30T14:30:00.000+01:00",
                "duration": 1800,
                "persons": ["Speaker"]
              }, {}]
            }"#,
        )
        .unwrap();

        let fahrplan = conference.to_fahrplan("38c3");
        let event = &fahrplan.schedule.events[0];

        assert_eq!(fahrplan.schedule.conference.acronym, "38c3");
        assert_eq!(fahrplan.schedule.events.len(), 2);
        assert_eq!(event.guid.as_deref(), Some("A"));
        assert_eq!(event.end.unwrap().to_rfc3339(), "2024-12-30T15:00:00+01:00");
        assert_eq!(fahrplan.search("speaker").len(), 1);
        assert_eq!(fahrplan.schedule.events[1].title, "Untitled recording");
    }

    #[test]
    fn excludes_subtitles_and_recordings_without_urls() {
        let subtitle = MediaRecording {
            mime_type: Some("text/vtt".into()),
            recording_url: Some("https://cdn.example/subtitles.vtt".into()),
            ..Default::default()
        };

        let missing_url = MediaRecording {
            mime_type: Some("video/mp4".into()),
            ..Default::default()
        };

        assert!(!subtitle.is_playable());
        assert!(!missing_url.is_playable());
    }
}
