mod xml;

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::media::{MediaConference, MediaEvent};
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
    /// Empty for schedules that omit it (30C3 and 31C3).
    #[serde(default)]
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

/// The sessions of one conference day, ordered by start time.
#[derive(Debug, Clone)]
pub struct SessionDay<'schedule> {
    /// Day number from the schedule, if the schedule declares this day.
    pub index: Option<u32>,
    /// `None` groups the sessions that have no start time.
    pub date: Option<NaiveDate>,
    pub events: Vec<&'schedule FahrplanEvent>,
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
    /// Number of the talk, in schedules that are older than GUIDs.
    #[serde(default)]
    pub number: Option<u64>,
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

fn normalize_legacy_schedule(mut value: serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::{Value, json};

    let schedule = value.get_mut("schedule")?.as_object_mut()?;
    if schedule.get("events").is_some_and(Value::is_array) {
        return None;
    }

    let conference = schedule.get_mut("conference")?.as_object_mut()?;
    let conference_rooms = conference
        .get("rooms")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let conference_tracks = conference
        .get("tracks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let days = conference.get_mut("days")?.as_array_mut()?;
    let mut events = Vec::new();
    let mut persons = Vec::new();

    for day in days.iter_mut() {
        let day_object = day.as_object_mut()?;
        let day_start = day_object.remove("day_start")?;
        let day_end = day_object.remove("day_end")?;
        day_object.insert("start".to_owned(), day_start);
        day_object.insert("end".to_owned(), day_end);

        let rooms = day_object.get_mut("rooms")?.as_object_mut()?;
        for (room_name, room_events) in rooms.iter_mut() {
            let room_events = room_events.as_array_mut()?;
            for event in room_events.iter_mut() {
                let event_object = event.as_object_mut()?;
                let mut room = json!({"name": room_name});
                if let Some(room_info) = conference_rooms.iter().find(|room| {
                    room.get("name").and_then(Value::as_str) == Some(room_name.as_str())
                }) {
                    for key in ["guid", "slug"] {
                        if let Some(value) = room_info.get(key) {
                            room[key] = value.clone();
                        }
                    }
                }
                event_object.insert("room".to_owned(), room);

                if let Some(number) = event_object.get("id").and_then(Value::as_u64) {
                    event_object.insert("number".to_owned(), json!(number));
                }

                if let Some(track) = event_object.get("track").and_then(Value::as_str) {
                    let slug = conference_tracks
                        .iter()
                        .find(|info| {
                            info.get("name").and_then(Value::as_str) == Some(track)
                                || info.get("slug").and_then(Value::as_str) == Some(track)
                        })
                        .and_then(|info| info.get("slug"))
                        .and_then(Value::as_str)
                        .unwrap_or(track);
                    event_object.insert("track".to_owned(), json!({"slug": slug}));
                } else {
                    event_object.remove("track");
                }

                let mut participants = Vec::new();
                for person in event_object
                    .remove("persons")
                    .and_then(|persons| persons.as_array().cloned())
                    .unwrap_or_default()
                {
                    let Some(name) = person
                        .get("name")
                        .or_else(|| person.get("public_name"))
                        .or_else(|| person.get("full_public_name"))
                        .and_then(Value::as_str)
                    else {
                        continue;
                    };
                    // 30C3 to 36C3 number the people, and share the numbers.
                    let guid = person
                        .get("guid")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| Some(format!("frab:{}", person.get("id")?.as_u64()?)));

                    if let Some(guid) = guid.as_deref()
                        && !persons.iter().any(|existing: &Value| {
                            existing.get("guid").and_then(Value::as_str) == Some(guid)
                        })
                    {
                        persons.push(json!({
                            "guid": guid,
                            "name": name,
                            "biography": person.get("biography"),
                            "url": person.get("url"),
                            "code": person.get("code"),
                            "avatar": person.get("avatar")
                        }));
                    }

                    participants.push(json!({
                        "guid": guid,
                        "name": name,
                        "role": "SPEAKER"
                    }));
                }
                event_object.insert("participants".to_owned(), Value::Array(participants));

                if let Some(language) = event_object.remove("language") {
                    let languages = language
                        .as_str()
                        .map(|language| {
                            language
                                .split(',')
                                .map(str::trim)
                                .filter(|language| !language.is_empty())
                                .map(str::to_owned)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    event_object.insert("languages".to_owned(), json!(languages));
                }

                if let Some(do_not_record) = event_object.remove("do_not_record")
                    && do_not_record.as_bool() == Some(true)
                {
                    event_object.insert("flags".to_owned(), json!(["DO_NOT_RECORD"]));
                }

                let start = event_object
                    .get("date")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let Some(start) = start {
                    event_object.insert("start".to_owned(), json!(start));
                }

                if !event_object.contains_key("end")
                    && let (Some(start), Some(duration)) = (
                        event_object.get("start").and_then(Value::as_str),
                        event_object.get("duration").and_then(Value::as_str),
                    )
                    && let (Ok(start), Some(seconds)) = (
                        chrono::DateTime::parse_from_rfc3339(start),
                        parse_legacy_duration(duration),
                    )
                {
                    let end = start + chrono::Duration::seconds(seconds);
                    event_object.insert("end".to_owned(), json!(end.to_rfc3339()));
                }

                event_object.remove("date");
                event_object.remove("duration");
                event_object.remove("start_time");
                events.push(event.clone());
            }
        }
        day_object.remove("rooms");
    }

    conference.insert("rooms".to_owned(), Value::Array(conference_rooms));

    if conference_tracks.is_empty() {
        let mut tracks = Vec::new();
        for event in &events {
            if let Some(slug) = event
                .get("track")
                .and_then(|track| track.get("slug"))
                .and_then(Value::as_str)
                && !tracks
                    .iter()
                    .any(|track: &Value| track.get("slug").and_then(Value::as_str) == Some(slug))
            {
                tracks.push(json!({"name": slug, "slug": slug}));
            }
        }
        conference.insert("tracks".to_owned(), Value::Array(tracks));
    }
    schedule.insert("events".to_owned(), Value::Array(events));
    schedule.insert("persons".to_owned(), Value::Array(persons));
    Some(value)
}

/// The number of a talk in a recording's slug, such as
/// "22C3-469-en-learning_cryptography" or "30C3_-_5605_-_en_-_saal_1_-_…".
fn event_number(slug: &str) -> Option<u64> {
    slug.split('-').nth(1)?.trim_matches('_').parse().ok()
}

fn parse_legacy_duration(duration: &str) -> Option<i64> {
    let mut parts = duration.split(':');
    let hours = parts.next()?.parse::<i64>().ok()?;
    let minutes = parts.next()?.parse::<i64>().ok()?;
    let seconds = parts
        .next()
        .map(str::parse::<i64>)
        .transpose()
        .ok()
        .flatten()
        .unwrap_or(0);
    if parts.next().is_some() || minutes >= 60 || seconds >= 60 {
        return None;
    }
    Some(hours * 3600 + minutes * 60 + seconds)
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
    /// An address, or an object that contains it.
    #[serde(default)]
    avatar: serde_json::Value,
}

impl Person {
    pub fn avatar_url(&self) -> Option<&str> {
        self.avatar
            .as_str()
            .or_else(|| self.avatar.get("url")?.as_str())
    }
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
    #[error("invalid schedule data: {0}")]
    ParseXml(#[from] quick_xml::DeError),
    #[error("no schedule URL candidates were provided")]
    NoScheduleUrls,
}

impl Fahrplan {
    pub fn from_json(json: &str) -> Result<Self, FahrplanError> {
        let value: serde_json::Value = serde_json::from_str(json)?;
        let normalized = normalize_legacy_schedule(value.clone());
        let value = normalized.as_ref().unwrap_or(&value);
        Ok(serde_json::from_value(value.clone())?)
    }

    /// Parses the XML format of the schedules before 30C3.
    pub fn from_xml(xml: &str) -> Result<Self, FahrplanError> {
        let schedule: xml::Schedule = quick_xml::de::from_str(xml)?;
        Self::from_json(&schedule.into_json().to_string())
    }

    pub fn fetch(url: &str) -> Result<Self, FahrplanError> {
        let response = reqwest::blocking::get(url)?.error_for_status()?;
        let text = response.text()?;
        if url.ends_with(".xml") {
            Self::from_xml(&text)
        } else {
            Self::from_json(&text)
        }
    }

    pub fn fetch_any(urls: &[String]) -> Result<Self, FahrplanError> {
        let mut last_error = None;

        for url in urls {
            match Self::fetch(url) {
                Ok(fahrplan) => return Ok(fahrplan),
                Err(error) => last_error = Some(error),
            }
        }

        Err(last_error.unwrap_or(FahrplanError::NoScheduleUrls))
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

    /// Explains why this schedule cannot stand in for `acronym`, if it cannot.
    ///
    /// Schedules that omit their acronym (30C3 and 31C3) are accepted.
    pub fn problem_for(&self, acronym: &str) -> Option<String> {
        let actual = &self.schedule.conference.acronym;
        if !actual.is_empty() && !actual.eq_ignore_ascii_case(acronym) {
            Some(format!("schedule belongs to {actual}"))
        } else if self.schedule.events.is_empty() {
            Some("schedule is empty".to_owned())
        } else {
            None
        }
    }

    /// Completes the schedule with what the archive knows about its talks.
    ///
    /// Sessions without a GUID (22C3 to 30C3) get that of their recording. Talks
    /// that were recorded, but are not in the schedule, are added. At 36C3 and
    /// 38C3 these are the talks on the stages of the assemblies.
    pub fn add_recordings(&mut self, media: &MediaConference) {
        let numbers: HashMap<u64, &str> = media
            .events
            .iter()
            .filter_map(|event| {
                Some((
                    event_number(event.slug.as_deref()?)?,
                    event.guid.as_deref()?,
                ))
            })
            .collect();
        for event in &mut self.schedule.events {
            if event.guid.is_none() {
                event.guid = event
                    .number
                    .and_then(|number| numbers.get(&number))
                    .map(|guid| (*guid).to_owned());
            }
        }

        let scheduled: HashSet<&str> = self
            .schedule
            .events
            .iter()
            .filter_map(|event| event.guid.as_deref())
            .collect();
        let missing: Vec<_> = media
            .events
            .iter()
            .filter(|event| {
                event
                    .guid
                    .as_deref()
                    .is_some_and(|guid| !scheduled.contains(guid))
            })
            .map(MediaEvent::to_schedule_event)
            .collect();
        self.schedule.events.extend(missing);
    }

    /// Groups every session by conference day, in chronological order.
    ///
    /// A session after midnight belongs to the conference day that is still
    /// running. Sessions outside all declared days are grouped by calendar
    /// date, and sessions without a start time come last.
    pub fn sessions_by_day(&self) -> Vec<SessionDay<'_>> {
        let mut groups: BTreeMap<(bool, Option<NaiveDate>), SessionDay<'_>> = BTreeMap::new();

        for event in &self.schedule.events {
            let day = event.start.and_then(|start| {
                self.schedule
                    .conference
                    .days
                    .iter()
                    .find(|day| day.start <= start && start < day.end)
            });
            let date = day
                .map(|day| day.date)
                .or_else(|| event.start.map(|start| start.date_naive()));

            let group = groups
                .entry((date.is_none(), date))
                .or_insert_with(|| SessionDay {
                    index: None,
                    date,
                    events: Vec::new(),
                });
            group.index = group.index.or(day.map(|day| day.index));
            group.events.push(event);
        }

        let mut days: Vec<_> = groups.into_values().collect();
        for day in &mut days {
            day.events.sort_by_key(|event| event.start);
        }
        days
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
    fn converts_legacy_nested_schedule_json() {
        let legacy = serde_json::json!({
            "schedule": {
                "version": "legacy-v1",
                "conference": {
                    "acronym": "oldc3",
                    "title": "Older Congress",
                    "days": [{
                        "index": 1,
                        "date": "2025-12-27",
                        "day_start": "2025-12-27T09:00:00+01:00",
                        "day_end": "2025-12-28T04:00:00+01:00",
                        "rooms": {
                            "Stage A": [{
                                "guid": "event-guid",
                                "date": "2025-12-27T11:00:00+01:00",
                                "duration": "00:30",
                                "title": "Legacy talk",
                                "subtitle": "A subtitle",
                                "track": "Security",
                                "language": "en,de",
                                "abstract": "Legacy abstract",
                                "description": "Legacy description",
                                "do_not_record": true,
                                "persons": [{
                                    "guid": "speaker-guid",
                                    "name": "Legacy speaker",
                                    "biography": "Legacy biography",
                                    "url": "https://example.com/speaker"
                                }]
                            }]
                        }
                    }],
                    "rooms": [{
                        "name": "Stage A",
                        "slug": "stage-a",
                        "guid": "room-guid"
                    }],
                    "tracks": [{"name": "Security", "slug": "security"}]
                }
            }
        });

        let schedule = Fahrplan::from_json(&legacy.to_string()).unwrap();
        let event = &schedule.schedule.events[0];

        assert_eq!(schedule.schedule.events.len(), 1);
        assert_eq!(event.guid.as_deref(), Some("event-guid"));
        assert_eq!(
            event.start.as_ref().unwrap().to_rfc3339(),
            "2025-12-27T11:00:00+01:00"
        );
        assert_eq!(
            event.end.as_ref().unwrap().to_rfc3339(),
            "2025-12-27T11:30:00+01:00"
        );
        assert_eq!(
            event.room.as_ref().and_then(|room| room.name.as_deref()),
            Some("Stage A")
        );
        assert_eq!(
            event.room.as_ref().and_then(|room| room.guid.as_deref()),
            Some("room-guid")
        );
        assert_eq!(
            event.track.as_ref().map(|track| track.slug.as_str()),
            Some("security")
        );
        assert_eq!(
            event.languages.as_deref(),
            Some(&["en".to_owned(), "de".to_owned()][..])
        );
        assert!(event.has_recording_opt_out());
        assert_eq!(event.participants[0].guid.as_deref(), Some("speaker-guid"));
        assert_eq!(
            schedule.schedule.persons[0].biography.as_deref(),
            Some("Legacy biography")
        );
        assert_eq!(
            schedule.schedule.persons[0].url.as_deref(),
            Some("https://example.com/speaker")
        );
    }

    #[test]
    fn accepts_old_schedules_without_acronym_and_with_full_public_name() {
        let legacy = serde_json::json!({"schedule": {"conference": {
            "title": "30C3",
            "days": [{
                "index": 0,
                "date": "2013-12-27",
                "day_start": "2013-12-27T10:00:00+01:00",
                "day_end": "2013-12-28T05:00:00+01:00",
                "rooms": {"Saal 1": [{
                    "title": "Opening Event",
                    "date": "2013-12-27T11:00:00+01:00",
                    "duration": "00:30",
                    "persons": [{"id": 1, "full_public_name": "Speaker"}]
                }]}
            }]
        }}});

        let schedule = Fahrplan::from_json(&legacy.to_string()).unwrap();

        assert_eq!(schedule.schedule.conference.acronym, "");
        assert_eq!(schedule.schedule.events[0].participants[0].name, "Speaker");
    }

    #[test]
    fn reads_xml_schedules() {
        let schedule = Fahrplan::from_xml(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <schedule>
              <conference>
                <title>22nd Congress</title>
                <release>2.2</release>
                <day_change>06:00</day_change>
              </conference>
              <day date="2005-12-27" index="1">
                <room name="Saal 1">
                  <event id="390">
                    <start>11:00</start>
                    <duration>01:30</duration>
                    <room>Saal 1</room>
                    <title>R&#228;tsel &amp; mehr</title>
                    <subtitle></subtitle>
                    <track>Community</track>
                    <language>German</language>
                    <abstract>About &lt;b&gt;this&lt;/b&gt;</abstract>
                    <persons>
                      <person id="4">First Speaker</person>
                      <person id="5">Second Speaker</person>
                    </persons>
                    <links><link href="https://example.com">Example</link></links>
                  </event>
                  <event id="391">
                    <start>00:15</start>
                    <duration>01:00</duration>
                    <title>After midnight</title>
                    <track></track>
                    <language></language>
                    <persons></persons>
                  </event>
                </room>
                <room name="Empty"></room>
              </day>
            </schedule>"#,
        )
        .unwrap();

        assert_eq!(schedule.schedule.conference.title, "22nd Congress");
        assert_eq!(schedule.problem_for("22c3"), None);
        let [talk, late] = &schedule.schedule.events[..] else {
            panic!("expected two events");
        };
        assert_eq!(talk.number, Some(390));
        assert_eq!(talk.title, "Rätsel & mehr");
        assert_eq!(talk.subtitle, None);
        assert_eq!(talk.languages.as_deref(), Some(&["de".to_owned()][..]));
        assert_eq!(talk.participants[1].name, "Second Speaker");
        assert_eq!(talk.track.as_ref().unwrap().slug, "Community");
        assert_eq!(talk.room.as_ref().unwrap().name.as_deref(), Some("Saal 1"));
        assert_eq!(talk.end.unwrap().to_rfc3339(), "2005-12-27T12:30:00+01:00");
        // A talk before the change of day belongs to the night of its day.
        assert_eq!(
            late.start.unwrap().to_rfc3339(),
            "2005-12-28T00:15:00+01:00"
        );
        assert!(late.track.is_none());
        assert_eq!(schedule.sessions_by_day().len(), 1);
    }

    #[test]
    fn completes_sessions_with_recordings() {
        let mut schedule = Fahrplan::from_json(
            &serde_json::json!({"schedule": {"conference": {
                "title": "30C3",
                "days": [{
                    "index": 0,
                    "date": "2013-12-27",
                    "day_start": "2013-12-27T10:00:00+01:00",
                    "day_end": "2013-12-28T05:00:00+01:00",
                    "rooms": {"Saal 1": [
                        {"title": "Opening Event", "id": 5605},
                        {"title": "Not recorded", "id": 5606},
                        {"title": "With GUID", "guid": "own", "id": 5607}
                    ]}
                }]
            }}})
            .to_string(),
        )
        .unwrap();
        let recording = |guid: &str, slug: &str, title: &str| MediaEvent {
            guid: Some(guid.to_owned()),
            slug: Some(slug.to_owned()),
            title: Some(title.to_owned()),
            ..MediaEvent::default()
        };
        let media = MediaConference {
            events: vec![
                recording("opening", "30C3_-_5605_-_en_-_saal_1", "30C3 Opening Event"),
                recording("own", "30c3-with-guid", "With GUID"),
                recording("other-stage", "30c3-not-recorded", "Not recorded"),
            ],
            ..MediaConference::default()
        };

        schedule.add_recordings(&media);

        let events: Vec<_> = schedule
            .schedule
            .events
            .iter()
            .map(|event| (event.title.as_str(), event.guid.as_deref()))
            .collect();
        assert_eq!(
            events,
            [
                ("Opening Event", Some("opening")),
                // The same title alone does not link a recording.
                ("Not recorded", None),
                ("With GUID", Some("own")),
                ("Not recorded", Some("other-stage")),
            ]
        );
    }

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

    #[test]
    fn groups_sessions_by_conference_day() {
        let schedule = Fahrplan::from_json(
            r#"{"schedule": {
                "conference": {"acronym": "test", "title": "Test", "days": [
                    {"index": 1, "date": "2026-12-27",
                     "start": "2026-12-27T10:00:00+01:00", "end": "2026-12-28T04:00:00+01:00"}
                ]},
                "events": [
                    {"title": "unscheduled"},
                    {"title": "after midnight", "start": "2026-12-28T00:30:00+01:00"},
                    {"title": "undeclared day", "start": "2026-12-28T11:00:00+01:00"},
                    {"title": "opening", "start": "2026-12-27T11:00:00+01:00"}
                ]
            }}"#,
        )
        .unwrap();

        let days: Vec<_> = schedule
            .sessions_by_day()
            .into_iter()
            .map(|day| {
                let titles: Vec<_> = day.events.iter().map(|e| e.title.clone()).collect();
                (day.index, day.date.map(|date| date.to_string()), titles)
            })
            .collect();

        assert_eq!(
            days,
            [
                (
                    Some(1),
                    Some("2026-12-27".to_owned()),
                    vec!["opening".to_owned(), "after midnight".to_owned()]
                ),
                (
                    None,
                    Some("2026-12-28".to_owned()),
                    vec!["undeclared day".to_owned()]
                ),
                (None, None, vec!["unscheduled".to_owned()]),
            ]
        );
    }

    #[test]
    fn rejects_schedules_of_other_conferences_and_empty_ones() {
        let schedule = |acronym: &str, events: &str| {
            Fahrplan::from_json(&format!(
                r#"{{"schedule": {{"conference": {{"acronym": "{acronym}", "title": "T"}},
                    "events": [{events}]}}}}"#
            ))
            .unwrap()
        };
        let talk = r#"{"title": "Talk"}"#;

        assert_eq!(schedule("40C3", talk).problem_for("40c3"), None);
        assert_eq!(schedule("", talk).problem_for("30c3"), None);
        assert!(schedule("39c3", talk).problem_for("40c3").is_some());
        assert!(schedule("40c3", "").problem_for("40c3").is_some());
    }
}
