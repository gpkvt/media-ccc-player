//! Loads the newest congress from the live services, as the Android app does.

use player_ffi::{Availability, fetch_congresses, fetch_programme, fetch_recordings};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let congresses = fetch_congresses()?;
    for congress in congresses.iter().take(5) {
        println!(
            "{} · {} · {:?}",
            congress.acronym, congress.title, congress.year
        );
    }

    let acronym = std::env::args().nth(1);
    let congress = congresses
        .into_iter()
        .find(|congress| acronym.as_ref().is_none_or(|a| a == &congress.acronym))
        .ok_or("no such congress")?;
    let programme = fetch_programme(congress)?;
    println!(
        "{} · recordings only: {} · recordings unavailable: {}",
        programme.title(),
        programme.recordings_only(),
        programme.recordings_unavailable()
    );

    let days = programme.days();
    for day in &days {
        let released = |talk: &&_| matches!(talk, player_ffi::Talk { availability, .. } if *availability == Availability::Released);
        println!(
            "day {:?} · {:?} · {} talks · {} released",
            day.number,
            day.date,
            day.talks.len(),
            day.talks.iter().filter(released).count()
        );
    }

    let guid = days
        .iter()
        .flat_map(|day| &day.talks)
        .find(|talk| talk.availability == Availability::Released)
        .and_then(|talk| talk.guid.clone());
    if let Some(guid) = guid {
        for recording in fetch_recordings(guid)? {
            println!(
                "{} {:?} {:?}",
                recording.mime_type, recording.languages, recording.height
            );
        }
    }
    Ok(())
}
