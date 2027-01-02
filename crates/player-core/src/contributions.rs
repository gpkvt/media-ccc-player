//! Finds the talks of a speaker at other congresses.
//!
//! The same person has different GUIDs over the years. People are linked only
//! by evidence that they are the same. An equal name is not enough.

use crate::fahrplan::{Fahrplan, Person};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// A short biography, such as "Hacker", says little about who wrote it.
const MIN_BIOGRAPHY_LENGTH: usize = 40;

/// The schedules of all congresses come from a few servers.
const CONCURRENCY: usize = 6;

/// Past schedules hardly change, so they are kept while the app runs.
static SCHEDULES: Mutex<Option<HashMap<String, Arc<Fahrplan>>>> = Mutex::new(None);

/// A congress whose schedule is searched.
#[derive(Clone, Debug)]
pub struct Source {
    pub acronym: String,
    pub schedule_urls: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Contribution {
    pub acronym: String,
    pub schedule: Arc<Fahrplan>,
    /// Indices of the events of `schedule`, in the order of time.
    pub events: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct Contributions {
    /// In the order of the sources.
    pub congresses: Vec<Contribution>,
    /// Every schedule could be searched.
    pub complete: bool,
}

/// Searches the schedules of `sources` for the speaker `guid` of `current`.
/// Downloads the schedules, which takes some seconds the first time.
pub fn fetch_contributions(current: &Fahrplan, guid: &str, sources: &[Source]) -> Contributions {
    // Parts of a congress, such as "35c3-oio", have no schedule of their own.
    let sources: Vec<_> = sources
        .iter()
        .filter(|source| !source.schedule_urls.is_empty() && !source.acronym.contains('-'))
        .collect();
    let schedules: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..CONCURRENCY)
            .map(|worker| {
                let sources = &sources;
                scope.spawn(move || {
                    let own = sources.iter().enumerate().skip(worker).step_by(CONCURRENCY);
                    own.map(|(index, source)| (index, fetch_schedule(source)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut fetched: Vec<_> = workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect();
        fetched.sort_by_key(|(index, _)| *index);
        fetched
    });

    let complete = schedules.len() == sources.len() && schedules.iter().all(|(_, s)| s.is_some());
    let schedules = schedules
        .into_iter()
        .filter_map(|(index, schedule)| Some((sources[index].acronym.clone(), schedule?)))
        .collect();
    Contributions {
        congresses: find(current, guid, schedules),
        complete,
    }
}

fn fetch_schedule(source: &Source) -> Option<Arc<Fahrplan>> {
    let cached = || SCHEDULES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(schedule) = cached().as_ref().and_then(|all| all.get(&source.acronym)) {
        return Some(Arc::clone(schedule));
    }

    let schedule = Arc::new(Fahrplan::fetch_any(&source.schedule_urls).ok()?);
    if schedule.problem_for(&source.acronym).is_some() {
        return None;
    }
    cached()
        .get_or_insert_default()
        .insert(source.acronym.clone(), Arc::clone(&schedule));
    Some(schedule)
}

fn find(
    current: &Fahrplan,
    guid: &str,
    schedules: Vec<(String, Arc<Fahrplan>)>,
) -> Vec<Contribution> {
    let mut known = HashSet::from([guid.to_owned()]);
    let people: Vec<(&str, Vec<String>)> = schedules
        .iter()
        .map(|(_, schedule)| schedule.as_ref())
        .chain([current])
        .flat_map(|schedule| &schedule.schedule.persons)
        .map(|person| (person.guid.as_str(), identities(person)))
        .collect();

    // A congress in between may link two others that have nothing in common.
    loop {
        let before = known.len();
        for (_, identities) in &people {
            if identities.iter().any(|identity| known.contains(identity)) {
                known.extend(identities.iter().cloned());
            }
        }
        if known.len() == before {
            break;
        }
    }

    let title = &current.schedule.conference.title;
    schedules
        .into_iter()
        .filter(|(_, schedule)| &schedule.schedule.conference.title != title)
        .filter_map(|(acronym, schedule)| {
            let all = &schedule.schedule.events;
            let mut events: Vec<_> = (0..all.len())
                .filter(|index| {
                    all[*index].participants.iter().any(|participant| {
                        participant
                            .guid
                            .as_ref()
                            .is_some_and(|guid| known.contains(guid))
                    })
                })
                .collect();
            events.sort_by_key(|index| all[*index].start);
            (!events.is_empty()).then_some(Contribution {
                acronym,
                schedule,
                events,
            })
        })
        .collect()
}

/// All that identifies a person, as texts that only match their own kind.
fn identities(person: &Person) -> Vec<String> {
    let mut identities = vec![person.guid.clone()];
    if let Some(code) = &person.code {
        identities.push(format!("account:{code}"));
    }
    if let Some(picture) = person.avatar_url().and_then(picture_identity) {
        identities.push(picture);
    }
    if let Some(biography) = person.biography.as_deref().map(str::trim)
        && biography.chars().count() >= MIN_BIOGRAPHY_LENGTH
    {
        let name = person.name.to_lowercase();
        identities.push(format!("biography:{name}:{biography}"));
    }
    identities
}

/// The address of a picture contains the account of its owner, or at least a
/// random part that is the same only for the same upload.
fn picture_identity(url: &str) -> Option<String> {
    // The number of the person, such as 5266 in ".../avatars/000/005/266/...".
    if let Some((_, path)) = url.split_once("frab.cccv.de/system/people/avatars/") {
        let number: String = path.split('/').take(3).collect();
        return number
            .parse::<u64>()
            .ok()
            .map(|number| format!("frab:{number}"));
    }

    // The account and a random part, such as "9AQE9H_GLlyOYG.webp".
    let (_, file) = url.split_once("/media/avatars/")?;
    let (stem, _) = file.rsplit_once('.')?;
    let (name, random) = stem.rsplit_once('_')?;
    let is_random = random.len() == 7
        && random.chars().all(|c| c.is_ascii_alphanumeric())
        && random.chars().skip(1).any(|c| !c.is_ascii_lowercase());
    if !is_random {
        return None;
    }
    let is_account = name.len() == 6
        && name != "AVATAR"
        && name
            .chars()
            .all(|c| "ABCDEFGHJKLMNPQRSTUVWXYZ3789".contains(c));
    Some(if is_account {
        format!("account:{name}")
    } else {
        format!("picture:{file}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn schedule(title: &str, persons: Value) -> Fahrplan {
        Fahrplan::from_json(
            &json!({"schedule": {"conference": {
                "title": title,
                "days": [{
                    "index": 1,
                    "date": "2023-12-27",
                    "day_start": "2023-12-27T06:00:00+01:00",
                    "day_end": "2023-12-28T06:00:00+01:00",
                    "rooms": {"Saal 1": persons.as_array().unwrap().iter().map(|person| json!({
                        "title": format!("Talk of {}", person["name"].as_str().unwrap()),
                        "date": "2023-12-27T11:00:00+01:00",
                        "duration": "00:30",
                        "persons": [person]
                    })).collect::<Vec<_>>()}
                }]
            }}})
            .to_string(),
        )
        .unwrap()
    }

    fn titles(found: &[Contribution]) -> Vec<(&str, &str)> {
        found
            .iter()
            .flat_map(|contribution| {
                contribution.events.iter().map(|index| {
                    (
                        contribution.acronym.as_str(),
                        contribution.schedule.schedule.events[*index].title.as_str(),
                    )
                })
            })
            .collect()
    }

    #[test]
    fn follows_a_person_over_changing_guids() {
        let frab = "https://frab.cccv.de/system/people/avatars/000/005/266/original/a.jpg";
        let biography = "Wrote more than one tool that reads the firmware of old phones.";
        let current = schedule(
            "40C3",
            json!([{"guid": "new", "name": "Ada",
                "avatar": "https://cfp.cccv.de/media/avatars/9AQE9H_GLlyOYG.webp"}]),
        );
        let others = vec![
            (
                "39c3".to_owned(),
                schedule(
                    "39C3",
                    json!([
                        {"guid": "middle", "name": "Ada L.", "biography": biography,
                         "avatar": "https://cfp.cccv.de/media/avatars/9AQE9H_I2z1NKj.webp"},
                        {"guid": "namesake", "name": "Ada"}
                    ]),
                )
                .into(),
            ),
            (
                "38c3".to_owned(),
                schedule("38C3", json!([{"guid": "other", "name": "Bob"}])).into(),
            ),
            (
                "37c3".to_owned(),
                schedule(
                    "37C3",
                    json!([{"guid": "old", "name": "ada l.", "biography": biography,
                        "avatar": frab}]),
                )
                .into(),
            ),
            (
                "36c3".to_owned(),
                schedule("36C3", json!([{"id": 5266, "name": "Lovelace"}])).into(),
            ),
            ("40c3".to_owned(), current.clone().into()),
        ];

        assert_eq!(
            titles(&find(&current, "new", others)),
            [
                ("39c3", "Talk of Ada L."),
                ("37c3", "Talk of ada l."),
                ("36c3", "Talk of Lovelace"),
            ]
        );
    }

    #[test]
    fn recognises_accounts_in_picture_addresses() {
        let identity =
            |file: &str| picture_identity(&format!("https://cfp.cccv.de/media/avatars/{file}"));
        assert_eq!(
            identity("9AQE9H_GLlyOYG.webp").as_deref(),
            Some("account:9AQE9H")
        );
        assert_eq!(
            identity("bunnie-avatar2_jfcTtmh.png").as_deref(),
            Some("picture:bunnie-avatar2_jfcTtmh.png")
        );
        // Anyone could call their picture like this.
        assert_eq!(identity("avatar.png"), None);
        assert_eq!(identity("my_picture.png"), None);
        assert_eq!(
            identity("AVATAR_GLlyOYG.png").as_deref(),
            Some("picture:AVATAR_GLlyOYG.png")
        );
    }
}
