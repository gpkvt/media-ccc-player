//! The XML format of the schedules of 22C3 to 29C3.

use chrono::{Days, NaiveDate, NaiveTime};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// All congresses took place in December.
const UTC_OFFSET: &str = "+01:00";

#[derive(Deserialize)]
pub(super) struct Schedule {
    conference: Conference,
    #[serde(default, rename = "day")]
    days: Vec<Day>,
}

#[derive(Deserialize)]
struct Conference {
    title: String,
    #[serde(default)]
    release: Option<String>,
    /// Talks that start earlier belong to the night of the day before.
    day_change: String,
}

#[derive(Deserialize)]
struct Day {
    #[serde(rename = "@date")]
    date: NaiveDate,
    #[serde(rename = "@index")]
    index: u32,
    #[serde(default, rename = "room")]
    rooms: Vec<Room>,
}

#[derive(Deserialize)]
struct Room {
    #[serde(rename = "@name")]
    name: String,
    #[serde(default, rename = "event")]
    events: Vec<Event>,
}

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "@id")]
    id: u64,
    start: String,
    duration: String,
    title: String,
    #[serde(default, rename = "type")]
    event_type: String,
    #[serde(default)]
    subtitle: String,
    #[serde(default)]
    track: String,
    #[serde(default)]
    language: String,
    #[serde(default, rename = "abstract")]
    abstract_text: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    persons: Persons,
}

#[derive(Default, Deserialize)]
struct Persons {
    #[serde(default, rename = "person")]
    persons: Vec<Person>,
}

#[derive(Deserialize)]
struct Person {
    /// The same at every congress with this format, but not at later ones.
    #[serde(rename = "@id")]
    id: u64,
    #[serde(default, rename = "$text")]
    name: String,
}

impl Schedule {
    /// Converts to the JSON format that followed with 30C3.
    pub(super) fn into_json(self) -> Value {
        let day_change = parse_time(&self.conference.day_change).unwrap_or_default();
        let days: Vec<_> = self
            .days
            .into_iter()
            .map(|day| day.into_json(day_change))
            .collect();

        json!({"schedule": {
            "version": self.conference.release,
            "conference": {"title": self.conference.title, "days": days}
        }})
    }
}

impl Day {
    fn into_json(self, day_change: NaiveTime) -> Value {
        let next_date = self.date.checked_add_days(Days::new(1));
        let next_date = next_date.unwrap_or(self.date);
        let mut rooms = Map::new();
        for room in self.rooms {
            let events: Vec<_> = room
                .events
                .into_iter()
                .map(|event| {
                    let start = parse_time(&event.start).map(|time| {
                        let date = if time < day_change {
                            next_date
                        } else {
                            self.date
                        };
                        timestamp(date, time)
                    });
                    event.into_json(start)
                })
                .collect();
            rooms.insert(room.name, Value::Array(events));
        }

        json!({
            "index": self.index,
            "date": self.date,
            "day_start": timestamp(self.date, day_change),
            "day_end": timestamp(next_date, day_change),
            "rooms": rooms
        })
    }
}

impl Event {
    fn into_json(self, start: Option<String>) -> Value {
        let language = match self.language.as_str() {
            "English" => "en",
            "German" => "de",
            language => language,
        };
        let persons: Vec<_> = self
            .persons
            .persons
            .iter()
            .filter(|person| !person.name.is_empty())
            .map(|person| {
                json!({
                    "guid": format!("pentabarf:{}", person.id),
                    "name": person.name
                })
            })
            .collect();

        let mut event = json!({
            "id": self.id,
            "duration": self.duration,
            "title": self.title,
            "type": self.event_type,
            "language": language,
            "persons": persons
        });
        let optional = [
            ("date", start.unwrap_or_default()),
            ("subtitle", self.subtitle),
            ("track", self.track),
            ("abstract", self.abstract_text),
            ("description", self.description),
        ];
        for (key, text) in optional {
            if !text.is_empty() {
                event[key] = json!(text);
            }
        }
        event
    }
}

fn parse_time(time: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(time, "%H:%M").ok()
}

fn timestamp(date: NaiveDate, time: NaiveTime) -> String {
    format!("{date}T{time}{UTC_OFFSET}")
}
