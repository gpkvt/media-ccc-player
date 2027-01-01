use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset, NaiveDate};
use serde::Deserialize;

const SCHEDULE_URL: &str =
    "https://fahrplan.events.ccc.de/congress/2026/schedules/schedule.v2.json";

#[derive(Debug, Clone, Deserialize)]
pub struct Fahrplan {
    pub schedule: Schedule,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Schedule {
    pub conference: Conference,
    #[serde(default)]
    pub events: Vec<FahrplanEvent>,
    #[serde(default)]
    pub persons: Vec<Person>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Conference {
    pub acronym: String,
    pub title: String,
    #[serde(default)]
    pub days: Vec<FahrplanDay>,
    #[serde(default)]
    pub rooms: Vec<RoomInfo>,
    #[serde(default)]
    pub tracks: Vec<TrackInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FahrplanDay {
    pub index: u32,
    pub date: NaiveDate,
    pub start: DateTime<FixedOffset>,
    pub end: DateTime<FixedOffset>,
}

/// Schedule2 permits either a plain string or a map of language codes to text.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum LocalizedText {
    Text(String),
    Translations(BTreeMap<String, String>),
}

impl LocalizedText {
    pub fn contains(&self, query: &str) -> bool {
        match self {
            Self::Text(text) => text.to_lowercase().contains(query),
            Self::Translations(translations) => translations
                .values()
                .any(|text| text.to_lowercase().contains(query)),
        }
    }

    pub fn get(&self, language: &str) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Translations(translations) => translations
                .get(language)
                .map(String::as_str)
                .or_else(|| translations.values().next().map(String::as_str)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct FahrplanEvent {
    #[serde(rename = "type", default)]
    pub event_type: String,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub start: Option<DateTime<FixedOffset>>,
    #[serde(default)]
    pub end: Option<DateTime<FixedOffset>>,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default, rename = "abstract")]
    pub abstract_text: Option<LocalizedText>,
    #[serde(default)]
    pub description: Option<LocalizedText>,
    #[serde(default)]
    pub participants: Vec<Participant>,
    #[serde(default)]
    pub room: Option<Room>,
    #[serde(default)]
    pub track: Option<Track>,
    #[serde(default)]
    pub languages: Option<Vec<String>>,
    #[serde(default)]
    pub flags: Vec<String>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub meta: serde_json::Value,
}

impl FahrplanEvent {
    /// A recording opt-out is explicit; absence of this flag does not
    /// guarantee that a room or event will be recorded.
    pub fn has_recording_opt_out(&self) -> bool {
        self.flags.iter().any(|flag| flag == "DO_NOT_RECORD")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Participant {
    #[serde(default)]
    pub guid: Option<String>,
    pub name: String,
    #[serde(default)]
    pub role: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Person {
    pub guid: String,
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub biography: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Room {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub guid: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomInfo {
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub guid: Option<String>,
    #[serde(default)]
    pub features: Option<RoomFeatures>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RoomFeatures {
    #[serde(default)]
    pub recording: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Track {
    pub slug: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrackInfo {
    pub name: String,
    pub slug: String,
}

#[derive(Debug, thiserror::Error)]
pub enum FahrplanError {
    #[error("request failed: {0}")]
    Request(#[from] reqwest::Error),
    #[error("invalid schedule data: {0}")]
    Parse(#[from] serde_json::Error),
}

impl Fahrplan {
    pub fn from_json(json: &str) -> Result<Self, FahrplanError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn fetch(url: &str) -> Result<Self, FahrplanError> {
        let response = reqwest::blocking::get(url)?.error_for_status()?;
        Ok(response.json()?)
    }

    pub fn fetch_default() -> Result<Self, FahrplanError> {
        Self::fetch(SCHEDULE_URL)
    }

    /// Search sessions, including localized descriptions and speaker
    /// biographies. Events without recordings remain part of the results.
    pub fn search(&self, query: &str) -> Vec<&FahrplanEvent> {
        let query = query.trim().to_lowercase();

        if query.is_empty() {
            return Vec::new();
        }

        self.schedule
            .events
            .iter()
            .filter(|event| self.event_matches(event, &query))
            .collect()
    }

    fn event_matches(&self, event: &FahrplanEvent, query: &str) -> bool {
        let text_matches = |text: &str| text.to_lowercase().contains(query);

        event.title.to_lowercase().contains(query)
            || event.subtitle.as_deref().is_some_and(text_matches)
            || event
                .abstract_text
                .as_ref()
                .is_some_and(|text| text.contains(query))
            || event
                .description
                .as_ref()
                .is_some_and(|text| text.contains(query))
            || event.participants.iter().any(|participant| {
                text_matches(&participant.name)
                    || participant.guid.as_deref().is_some_and(|guid| {
                        self.schedule.persons.iter().any(|person| {
                            person.guid == guid
                                && (text_matches(&person.name)
                                    || person.biography.as_deref().is_some_and(text_matches))
                        })
                    })
            })
            || event.room.as_ref().is_some_and(|room| {
                room.name.as_deref().is_some_and(text_matches)
                    || room.guid.as_deref().is_some_and(|guid| {
                        self.schedule.conference.rooms.iter().any(|info| {
                            info.guid.as_deref() == Some(guid) && text_matches(&info.name)
                        })
                    })
            })
            || event.track.as_ref().is_some_and(|track| {
                text_matches(&track.slug)
                    || self
                        .schedule
                        .conference
                        .tracks
                        .iter()
                        .any(|info| info.slug == track.slug && text_matches(&info.name))
            })
    }

    pub fn search_people(&self, query: &str) -> Vec<&Person> {
        let query = query.trim().to_lowercase();

        if query.is_empty() {
            return Vec::new();
        }

        self.schedule
            .persons
            .iter()
            .filter(|person| {
                person.name.to_lowercase().contains(&query)
                    || person
                        .biography
                        .as_deref()
                        .is_some_and(|bio| bio.to_lowercase().contains(&query))
            })
            .collect()
    }

    pub fn speaker_events(&self, speaker_guid: &str) -> Vec<&FahrplanEvent> {
        self.schedule
            .events
            .iter()
            .filter(|event| {
                event
                    .participants
                    .iter()
                    .any(|person| person.guid.as_deref() == Some(speaker_guid))
            })
            .collect()
    }

    pub fn room_for_event(&self, event: &FahrplanEvent) -> Option<&RoomInfo> {
        let room = event.room.as_ref()?;
        let guid = room.guid.as_deref()?;

        self.schedule
            .conference
            .rooms
            .iter()
            .find(|info| info.guid.as_deref() == Some(guid))
    }

    pub fn track_name_for_event(&self, event: &FahrplanEvent) -> Option<&str> {
        let slug = &event.track.as_ref()?.slug;

        self.schedule
            .conference
            .tracks
            .iter()
            .find(|track| &track.slug == slug)
            .map(|track| track.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
    {
      "schedule": {
        "version": "test-v1",
        "state": "PUBLISHED",
        "conference": {
          "acronym": "test",
          "title": "Test Congress",
          "days": [],
          "rooms": [{
            "name": "Stage A",
            "guid": "room-1",
            "features": {"recording": "RECORD_BY_DEFAULT"}
          }],
          "tracks": [{"name": "Security", "slug": "security"}]
        },
        "persons": [{
          "guid": "speaker-1",
          "name": "Example Speaker",
          "biography": "Researcher working on network privacy"
        }],
        "events": [{
          "type": "TALK",
          "guid": "event-1",
          "start": "2026-12-27T11:00:00+01:00",
          "end": "2026-12-27T11:30:00+01:00",
          "title": "A test talk",
          "abstract": {
            "en": "Testing the schedule parser",
            "de": "Test des Fahrplan-Parsers"
          },
          "description": "A plain description",
          "participants": [{
            "guid": "speaker-1",
            "name": "Example Speaker",
            "role": "SPEAKER"
          }],
          "room": {"guid": "room-1"},
          "track": {"slug": "security"},
          "languages": ["en"],
          "flags": ["DO_NOT_RECORD"]
        }]
      }
    }
    "#;

    #[test]
    fn parses_schedule_and_searches_speakers() {
        let schedule = Fahrplan::from_json(SAMPLE).unwrap();

        assert_eq!(schedule.schedule.conference.acronym, "test");
        assert_eq!(schedule.schedule.events.len(), 1);
        assert_eq!(schedule.search("example speaker").len(), 1);
        assert_eq!(schedule.search("security").len(), 1);
        assert_eq!(schedule.search("researcher").len(), 1);
        assert_eq!(schedule.search_people("network privacy").len(), 1);
        assert_eq!(schedule.speaker_events("speaker-1").len(), 1);
    }

    #[test]
    fn supports_localized_text_and_room_references() {
        let schedule = Fahrplan::from_json(SAMPLE).unwrap();
        let event = &schedule.schedule.events[0];

        assert!(
            event
                .abstract_text
                .as_ref()
                .unwrap()
                .contains("fahrplan-parser")
        );

        assert_eq!(
            event.abstract_text.as_ref().unwrap().get("en"),
            Some("Testing the schedule parser")
        );
        assert_eq!(schedule.room_for_event(event).unwrap().name, "Stage A");
        assert_eq!(schedule.track_name_for_event(event), Some("Security"));
    }

    #[test]
    fn preserves_recording_restrictions_without_hiding_event() {
        let schedule = Fahrplan::from_json(SAMPLE).unwrap();
        let event = &schedule.schedule.events[0];

        assert!(event.has_recording_opt_out());
        assert_eq!(schedule.search("test talk").len(), 1);
    }

    #[test]
    fn empty_search_returns_no_results() {
        let schedule = Fahrplan::from_json(SAMPLE).unwrap();

        assert!(schedule.search("").is_empty());
        assert!(schedule.search_people("  ").is_empty());
    }
}
